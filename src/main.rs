/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;

use embedder_traits::user_contents::UserScript;
use euclid::Scale;
use servo::{
    Code, InputEvent, Key, KeyState, KeyboardEvent, Location, Modifiers as ServoModifiers,
    MouseButton as ServoMouseButton, MouseButtonAction, MouseButtonEvent, MouseMoveEvent,
    NamedKey as ServoNamedKey, RenderingContext, Servo, ServoBuilder, UserContentManager, WebView,
    WebViewBuilder, WheelDelta, WheelEvent, WheelMode, WindowRenderingContext,
};
use servo_config::opts::Opts;
use url::Url;
use webrender_api::units::DevicePoint;
use winit::dpi::LogicalSize;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key as WinitKey, KeyLocation, ModifiersState, PhysicalKey};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{Window, WindowId};

mod browser_data;
mod display;
mod navigation;
use browser_data::BrowserData;
use display::safe_page_title;
use navigation::{google_search_url, home_page_url, internal_html_url, resolve_input};

const HOME: &str = "about:home";
const CREDIT: &str = "Project by: Vinicius Fattobene";

fn main() -> Result<(), Box<dyn Error>> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("falha ao configurar TLS");

    let data_path = BrowserData::data_path()?;
    let mut data = BrowserData::load(&data_path)?;
    let mut args = std::env::args().skip(1);
    let initial_input = match args.next().as_deref() {
        Some("--list-profiles") => {
            for profile in data.profiles() {
                println!(
                    "{}\t{}\t{} favoritos",
                    profile.id,
                    profile.name,
                    profile.bookmarks.len()
                );
            }
            return Ok(());
        }
        Some("--create-profile") => {
            let name = args.next().ok_or("informe o nome do perfil")?;
            let id = data.create_profile(&name)?;
            data.save(&data_path)?;
            println!("Perfil criado: {id}");
            return Ok(());
        }
        Some("--profile") => {
            let id = args.next().ok_or("informe o ID do perfil")?;
            data.switch_profile(&id)?;
            data.save(&data_path)?;
            args.next().unwrap_or_else(|| HOME.to_owned())
        }
        Some("--import-bookmarks") => {
            let path = PathBuf::from(args.next().ok_or("informe o arquivo HTML")?);
            if fs::metadata(&path)?.len() > 100_000_000 {
                return Err("arquivo HTML maior que 100 MB".into());
            }
            let count = data.import_html(&fs::read_to_string(path)?);
            data.save(&data_path)?;
            println!(
                "{count} favoritos importados para {}",
                data.active_profile().name
            );
            return Ok(());
        }
        Some("--export-bookmarks") => {
            let path = PathBuf::from(args.next().ok_or("informe o arquivo HTML de destino")?);
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)?;
            file.write_all(data.export_html().as_bytes())?;
            println!("Favoritos exportados para {}", path.display());
            return Ok(());
        }
        Some("--backup-data") => {
            let path = PathBuf::from(args.next().ok_or("informe o arquivo JSON de destino")?);
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)?;
            file.write_all(&serde_json::to_vec_pretty(&data)?)?;
            println!("Backup local salvo em {}", path.display());
            return Ok(());
        }
        Some("--restore-data") => {
            let path = PathBuf::from(args.next().ok_or("informe o arquivo JSON de backup")?);
            if !path.is_file() {
                return Err("arquivo de backup não encontrado".into());
            }
            data = BrowserData::load_backup_exact(&path)?;
            data.save(&data_path)?;
            println!("Perfis e favoritos restaurados");
            return Ok(());
        }
        Some(value) => value.to_owned(),
        None => HOME.to_owned(),
    };
    let profile_dir = data_path
        .parent()
        .ok_or("diretório de dados inválido")?
        .join("profiles")
        .join(&data.active_profile().id);
    fs::create_dir_all(&profile_dir)?;
    let home_url = home_page_url()?;
    let initial_url = if initial_input == HOME {
        home_url.clone()
    } else {
        resolve_input(&initial_input)?
    };
    let event_loop = EventLoop::with_user_event().build()?;
    let mut app = App::Initial {
        waker: Waker(event_loop.create_proxy()),
        initial_url,
        home_url,
        data,
        data_path,
        profile_dir,
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}

struct Browser {
    window: Window,
    servo: Servo,
    rendering_context: Rc<WindowRenderingContext>,
    webview: RefCell<Option<WebView>>,
    cursor: Cell<(f32, f32)>,
    modifiers: Cell<ModifiersState>,
    address_input: RefCell<Option<AddressInput>>,
    current_url: RefCell<String>,
    home_url: Url,
    page_title: RefCell<Option<String>>,
    animating: Cell<bool>,
    data: RefCell<BrowserData>,
    data_path: PathBuf,
}

struct AddressInput {
    text: String,
    selected: bool,
    mode: InputMode,
}

#[derive(Clone, Copy)]
enum InputMode {
    Address,
    GoogleSearch,
    NewProfile,
}

impl Browser {
    fn update_title(&self) {
        let title = if let Some(address) = self.address_input.borrow().as_ref() {
            let label = match address.mode {
                InputMode::Address => "URL ou pesquisa",
                InputMode::GoogleSearch => "Pesquisar no Google",
                InputMode::NewProfile => "Nome do novo perfil",
            };
            let selected = if address.selected {
                " [selecionado]"
            } else {
                ""
            };
            format!(
                "{label}: {}{selected}  [Enter para confirmar; Esc para cancelar]",
                address.text
            )
        } else {
            let page = self.page_title.borrow();
            let page = page.as_deref().unwrap_or("Servo Rust Browser");
            format!("{} — {page}", self.current_url.borrow())
        };
        let profile = self.data.borrow().active_profile().name.clone();
        self.window
            .set_title(&format!("{title} | {profile} | {CREDIT}"));
    }

    fn notice(&self, message: &str) {
        self.window.set_title(&format!("{CREDIT} | {message}"));
    }

    fn open_internal_page(&self, html: String) {
        match internal_html_url(&html) {
            Ok(url) => {
                if let Some(webview) = self.webview.borrow().as_ref() {
                    webview.load(url);
                }
            }
            Err(error) => self.notice(&format!("Falha ao abrir página interna: {error}")),
        }
    }

    fn restart_with_profile(&self, id: &str, event_loop: &ActiveEventLoop) {
        match std::env::current_exe()
            .and_then(|exe| Command::new(exe).arg("--profile").arg(id).spawn())
        {
            Ok(_) => event_loop.exit(),
            Err(error) => self.notice(&format!("Falha ao trocar de perfil: {error}")),
        }
    }

    fn current_point(&self) -> servo::WebViewPoint {
        let (x, y) = self.cursor.get();
        DevicePoint::new(x, y).into()
    }

    fn handle_key(&self, event: KeyEvent, event_loop: &ActiveEventLoop) {
        let down = event.state == ElementState::Pressed;
        let mods = self.modifiers.get();

        if self.address_input.borrow().is_some() {
            if !down {
                return;
            }
            match &event.logical_key {
                WinitKey::Named(winit::keyboard::NamedKey::Escape) => {
                    *self.address_input.borrow_mut() = None;
                }
                WinitKey::Named(winit::keyboard::NamedKey::Enter) => {
                    let (value, mode) = {
                        let input = self.address_input.borrow();
                        let input = input.as_ref().expect("entrada ativa");
                        (input.text.clone(), input.mode)
                    };
                    if matches!(mode, InputMode::NewProfile) {
                        let result = self.data.borrow_mut().create_profile(&value);
                        match result {
                            Ok(id) => {
                                if let Err(error) = self.data.borrow().save(&self.data_path) {
                                    self.notice(&format!("Falha ao salvar perfil: {error}"));
                                    return;
                                }
                                *self.address_input.borrow_mut() = None;
                                self.restart_with_profile(&id, event_loop);
                            }
                            Err(error) => self.notice(&format!("Nome inválido: {error}")),
                        }
                        return;
                    }
                    let target = match mode {
                        InputMode::Address => resolve_input(&value),
                        InputMode::GoogleSearch => google_search_url(&value),
                        InputMode::NewProfile => unreachable!(),
                    };
                    match target {
                        Ok(url) => {
                            *self.address_input.borrow_mut() = None;
                            if let Some(webview) = self.webview.borrow().as_ref() {
                                webview.load(url);
                            }
                        }
                        Err(error) => {
                            self.window.set_title(&format!(
                                "{CREDIT} | Entrada inválida: {error} — {value}"
                            ));
                            return;
                        }
                    }
                }
                WinitKey::Named(winit::keyboard::NamedKey::Backspace) => {
                    if let Some(address) = self.address_input.borrow_mut().as_mut() {
                        if address.selected {
                            address.text.clear();
                            address.selected = false;
                        } else {
                            address.text.pop();
                        }
                    }
                }
                WinitKey::Character(text) if !mods.control_key() && !mods.alt_key() => {
                    if let Some(address) = self.address_input.borrow_mut().as_mut() {
                        if address.selected {
                            address.text.clear();
                            address.selected = false;
                        }
                        address.text.push_str(text);
                    }
                }
                _ => {}
            }
            self.update_title();
            return;
        }

        if down && mods.control_key() {
            if let WinitKey::Character(text) = &event.logical_key {
                if mods.shift_key() && text.eq_ignore_ascii_case("n") {
                    *self.address_input.borrow_mut() = Some(AddressInput {
                        text: String::new(),
                        selected: false,
                        mode: InputMode::NewProfile,
                    });
                    self.update_title();
                    return;
                }
                if mods.shift_key() && text.eq_ignore_ascii_case("u") {
                    self.open_internal_page(self.data.borrow().profiles_page());
                    return;
                }
                if mods.shift_key() && text.eq_ignore_ascii_case("p") {
                    let next_id = {
                        let data = self.data.borrow();
                        let profiles = data.profiles();
                        let active = profiles
                            .iter()
                            .position(|p| p.id == data.active_profile().id)
                            .unwrap_or(0);
                        profiles[(active + 1) % profiles.len()].id.clone()
                    };
                    self.restart_with_profile(&next_id, event_loop);
                    return;
                }
                if text.eq_ignore_ascii_case("l") {
                    *self.address_input.borrow_mut() = Some(AddressInput {
                        text: if self.current_url.borrow().starts_with("http") {
                            self.current_url.borrow().clone()
                        } else {
                            String::new()
                        },
                        selected: true,
                        mode: InputMode::Address,
                    });
                    self.update_title();
                    return;
                }
                if text.eq_ignore_ascii_case("k") {
                    *self.address_input.borrow_mut() = Some(AddressInput {
                        text: String::new(),
                        selected: false,
                        mode: InputMode::GoogleSearch,
                    });
                    self.update_title();
                    return;
                }
                if text.eq_ignore_ascii_case("r") {
                    if let Some(webview) = self.webview.borrow().as_ref() {
                        webview.reload();
                    }
                    return;
                }
                if text.eq_ignore_ascii_case("b") {
                    self.open_internal_page(self.data.borrow().bookmarks_page());
                    return;
                }
                if !mods.alt_key() && text.eq_ignore_ascii_case("d") {
                    let url = self.current_url.borrow().clone();
                    let title = self.page_title.borrow().clone().unwrap_or_default();
                    let result = self.data.borrow_mut().add_bookmark(&url, &title);
                    match result {
                        Ok(added) => {
                            if let Err(error) = self.data.borrow().save(&self.data_path) {
                                self.notice(&format!("Falha ao salvar favorito: {error}"));
                            } else if added {
                                self.notice("Favorito salvo");
                            } else {
                                self.notice("Esta página já está nos favoritos");
                            }
                        }
                        Err(error) => self.notice(&format!("Favorito não salvo: {error}")),
                    }
                    return;
                }
            }
        }
        if down && mods.control_key() && mods.alt_key() {
            if let WinitKey::Character(text) = &event.logical_key {
                if text.eq_ignore_ascii_case("d") {
                    let url = self.current_url.borrow().clone();
                    if self.data.borrow_mut().remove_bookmark(&url) {
                        if let Err(error) = self.data.borrow().save(&self.data_path) {
                            self.notice(&format!("Falha ao atualizar favoritos: {error}"));
                        } else {
                            self.notice("Favorito removido");
                        }
                    } else {
                        self.notice("Esta página não está nos favoritos");
                    }
                    return;
                }
            }
        }
        if down && mods.alt_key() {
            if let Some(webview) = self.webview.borrow().as_ref() {
                match &event.logical_key {
                    WinitKey::Named(winit::keyboard::NamedKey::Home) => {
                        webview.load(self.home_url.clone());
                        return;
                    }
                    WinitKey::Named(winit::keyboard::NamedKey::ArrowLeft)
                        if webview.can_go_back() =>
                    {
                        webview.go_back(1);
                        return;
                    }
                    WinitKey::Named(winit::keyboard::NamedKey::ArrowRight)
                        if webview.can_go_forward() =>
                    {
                        webview.go_forward(1);
                        return;
                    }
                    _ => {}
                }
            }
        }

        let key = match &event.logical_key {
            WinitKey::Character(text) => Key::Character(text.to_string()),
            WinitKey::Named(named) => Key::Named(
                format!("{named:?}")
                    .parse()
                    .unwrap_or(ServoNamedKey::Unidentified),
            ),
            _ => Key::Named(ServoNamedKey::Unidentified),
        };
        let code = match event.physical_key {
            PhysicalKey::Code(code) => format!("{code:?}").parse().unwrap_or(Code::Unidentified),
            _ => Code::Unidentified,
        };
        let location = match event.location {
            KeyLocation::Left => Location::Left,
            KeyLocation::Right => Location::Right,
            KeyLocation::Numpad => Location::Numpad,
            KeyLocation::Standard => Location::Standard,
        };
        let mut modifiers = ServoModifiers::empty();
        if mods.control_key() {
            modifiers.insert(ServoModifiers::CONTROL);
        }
        if mods.shift_key() {
            modifiers.insert(ServoModifiers::SHIFT);
        }
        if mods.alt_key() {
            modifiers.insert(ServoModifiers::ALT);
        }
        if mods.super_key() {
            modifiers.insert(ServoModifiers::META);
        }
        let state = if down { KeyState::Down } else { KeyState::Up };
        let keyboard = KeyboardEvent::new_without_event(
            state,
            key,
            code,
            location,
            modifiers,
            event.repeat,
            false,
        );
        if let Some(webview) = self.webview.borrow().as_ref() {
            webview.notify_input_event(InputEvent::Keyboard(keyboard));
        }
    }
}

impl servo::WebViewDelegate for Browser {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.window.request_redraw();
    }

    fn notify_url_changed(&self, _: WebView, url: Url) {
        *self.current_url.borrow_mut() = if url == self.home_url {
            "Página inicial".to_owned()
        } else if url.scheme() == "data" {
            "Página interna".to_owned()
        } else {
            url.to_string()
        };
        self.update_title();
    }

    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        if let Some(value) = title.as_deref() {
            if value.starts_with("BENCH_RESULT:") || value.starts_with("BENCH_ERROR:") {
                println!("{value}");
            }
        }
        *self.page_title.borrow_mut() = title.map(|value| safe_page_title(&value));
        self.update_title();
    }

    fn notify_animating_changed(&self, _: WebView, animating: bool) {
        self.animating.set(animating);
        if animating {
            self.window.request_redraw();
        }
    }
}

enum App {
    Initial {
        waker: Waker,
        initial_url: Url,
        home_url: Url,
        data: BrowserData,
        data_path: PathBuf,
        profile_dir: PathBuf,
    },
    Running(Rc<Browser>),
}

impl ApplicationHandler<WakerEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let App::Initial {
            waker,
            initial_url,
            home_url,
            data,
            data_path,
            profile_dir,
        } = self
        else {
            return;
        };
        let mut opts = Opts::default();
        opts.config_dir = Some(profile_dir.clone());
        let display_handle = event_loop.display_handle().expect("display indisponível");
        let window = event_loop
            .create_window(
                Window::default_attributes()
                    .with_title(CREDIT)
                    .with_inner_size(LogicalSize::new(1180.0, 720.0)),
            )
            .expect("falha ao criar janela");
        let window_handle = window.window_handle().expect("janela indisponível");
        let rendering_context = Rc::new(
            WindowRenderingContext::new(display_handle, window_handle, window.inner_size())
                .expect("falha ao criar contexto de renderização"),
        );
        rendering_context
            .make_current()
            .expect("falha ao ativar contexto");
        let servo = ServoBuilder::default()
            .opts(opts)
            .event_loop_waker(Box::new(waker.clone()))
            .build();
        servo.setup_logging();

        let browser = Rc::new(Browser {
            window,
            servo,
            rendering_context,
            webview: RefCell::new(None),
            cursor: Cell::new((0.0, 0.0)),
            modifiers: Cell::new(ModifiersState::empty()),
            address_input: RefCell::new(None),
            current_url: RefCell::new(if *initial_url == *home_url {
                "Página inicial".to_owned()
            } else {
                initial_url.to_string()
            }),
            home_url: home_url.clone(),
            page_title: RefCell::new(None),
            animating: Cell::new(false),
            data: RefCell::new(std::mem::take(data)),
            data_path: data_path.clone(),
        });
        let content_manager = Rc::new(UserContentManager::new(&browser.servo));
        content_manager.add_script(Rc::new(UserScript::new(
            include_str!("badge.js").to_owned(),
            None,
        )));
        let webview = WebViewBuilder::new(&browser.servo, browser.rendering_context.clone())
            .url(initial_url.clone())
            .hidpi_scale_factor(Scale::new(browser.window.scale_factor() as f32))
            .delegate(browser.clone())
            .user_content_manager(content_manager)
            .build();
        *browser.webview.borrow_mut() = Some(webview);
        browser.update_title();
        browser.servo.spin_event_loop();
        browser.window.request_redraw();
        *self = App::Running(browser);
    }

    fn user_event(&mut self, _: &ActiveEventLoop, _: WakerEvent) {
        if let App::Running(browser) = self {
            browser.servo.spin_event_loop();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let App::Running(browser) = self else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                browser.servo.spin_event_loop();
                if let Some(webview) = browser.webview.borrow().as_ref() {
                    webview.paint();
                    browser.rendering_context.present();
                }
                if browser.animating.get() {
                    browser.window.request_redraw();
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(webview) = browser.webview.borrow().as_ref() {
                    webview.resize(size);
                }
                browser.servo.spin_event_loop();
            }
            WindowEvent::CursorMoved { position, .. } => {
                browser.cursor.set((position.x as f32, position.y as f32));
                if let Some(webview) = browser.webview.borrow().as_ref() {
                    webview.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(
                        browser.current_point(),
                    )));
                }
                browser.servo.spin_event_loop();
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => ServoMouseButton::Primary,
                    MouseButton::Middle => ServoMouseButton::Auxiliary,
                    MouseButton::Right => ServoMouseButton::Secondary,
                    MouseButton::Back => ServoMouseButton::Back,
                    MouseButton::Forward => ServoMouseButton::Forward,
                    MouseButton::Other(number) => ServoMouseButton::Other(number),
                };
                let action = if state == ElementState::Pressed {
                    MouseButtonAction::Down
                } else {
                    MouseButtonAction::Up
                };
                if let Some(webview) = browser.webview.borrow().as_ref() {
                    webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(
                        action,
                        button,
                        browser.current_point(),
                    )));
                }
                browser.servo.spin_event_loop();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (x, y, mode) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => {
                        ((x * 76.0) as f64, (y * 76.0) as f64, WheelMode::DeltaLine)
                    }
                    MouseScrollDelta::PixelDelta(point) => {
                        (point.x, point.y, WheelMode::DeltaPixel)
                    }
                };
                if let Some(webview) = browser.webview.borrow().as_ref() {
                    webview.notify_input_event(InputEvent::Wheel(WheelEvent::new(
                        WheelDelta { x, y, z: 0.0, mode },
                        browser.current_point(),
                        ServoModifiers::default(),
                    )));
                }
                browser.servo.spin_event_loop();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                browser.modifiers.set(modifiers.state());
            }
            WindowEvent::KeyboardInput { event, .. } => {
                browser.handle_key(event, event_loop);
                browser.servo.spin_event_loop();
            }
            _ => {}
        }
    }
}

#[derive(Clone)]
struct Waker(winit::event_loop::EventLoopProxy<WakerEvent>);

#[derive(Debug)]
struct WakerEvent;

impl embedder_traits::EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn embedder_traits::EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {
        let _ = self.0.send_event(WakerEvent);
    }
}
