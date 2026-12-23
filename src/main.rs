/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::rc::Rc;

use euclid::Scale;
use servo::{
    Code, InputEvent, Key, KeyState, KeyboardEvent, Location, Modifiers as ServoModifiers,
    MouseButton as ServoMouseButton, MouseButtonAction, MouseButtonEvent, MouseMoveEvent,
    NamedKey as ServoNamedKey, RenderingContext, Servo, ServoBuilder, WebView, WebViewBuilder,
    WheelDelta, WheelEvent, WheelMode, WindowRenderingContext,
};
use url::Url;
use webrender_api::units::DevicePoint;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key as WinitKey, KeyLocation, ModifiersState, PhysicalKey};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{Window, WindowId};

const HOME: &str = "https://www.google.com/";

fn google_search_url(query: &str) -> Result<Url, Box<dyn Error>> {
    let query = query.trim();
    if query.is_empty() {
        return Err("digite uma pesquisa".into());
    }
    Ok(Url::parse_with_params(
        "https://www.google.com/search",
        &[("q", query)],
    )?)
}

fn resolve_input(input: &str) -> Result<Url, Box<dyn Error>> {
    let input = input.trim();
    if input.is_empty() {
        return Err("digite uma URL ou pesquisa".into());
    }
    let looks_like_url = input.contains("://")
        || input.starts_with("localhost")
        || (!input.chars().any(char::is_whitespace) && input.contains('.'));
    if !looks_like_url {
        return google_search_url(input);
    }
    let value = if input.contains("://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };
    let url = Url::parse(&value)?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err("somente URLs HTTP/HTTPS são aceitas".into());
    }
    Ok(url)
}

fn main() -> Result<(), Box<dyn Error>> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("falha ao configurar TLS");

    let initial_url = resolve_input(&std::env::args().nth(1).unwrap_or_else(|| HOME.to_owned()))?;
    let event_loop = EventLoop::with_user_event().build()?;
    let mut app = App::Initial {
        waker: Waker(event_loop.create_proxy()),
        initial_url,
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
    page_title: RefCell<Option<String>>,
    animating: Cell<bool>,
}

struct AddressInput {
    text: String,
    selected: bool,
    search_only: bool,
}

impl Browser {
    fn update_title(&self) {
        let title = if let Some(address) = self.address_input.borrow().as_ref() {
            let label = if address.search_only {
                "Pesquisar no Google"
            } else {
                "URL ou pesquisa"
            };
            let selected = if address.selected {
                " [selecionado]"
            } else {
                ""
            };
            format!(
                "{label}: {}{selected}  [Enter para abrir; Esc para cancelar]",
                address.text
            )
        } else {
            let page = self.page_title.borrow();
            let page = page.as_deref().unwrap_or("Servo Rust Browser");
            format!("{page} — {}", self.current_url.borrow())
        };
        self.window.set_title(&title);
    }

    fn current_point(&self) -> servo::WebViewPoint {
        let (x, y) = self.cursor.get();
        DevicePoint::new(x, y).into()
    }

    fn handle_key(&self, event: KeyEvent) {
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
                    let (value, search_only) = {
                        let input = self.address_input.borrow();
                        let input = input.as_ref().expect("entrada ativa");
                        (input.text.clone(), input.search_only)
                    };
                    let target = if search_only {
                        google_search_url(&value)
                    } else {
                        resolve_input(&value)
                    };
                    match target {
                        Ok(url) => {
                            *self.address_input.borrow_mut() = None;
                            if let Some(webview) = self.webview.borrow().as_ref() {
                                webview.load(url);
                            }
                        }
                        Err(error) => {
                            self.window
                                .set_title(&format!("Entrada inválida: {error} — {value}"));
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
                if text.eq_ignore_ascii_case("l") {
                    *self.address_input.borrow_mut() = Some(AddressInput {
                        text: self.current_url.borrow().clone(),
                        selected: true,
                        search_only: false,
                    });
                    self.update_title();
                    return;
                }
                if text.eq_ignore_ascii_case("k") {
                    *self.address_input.borrow_mut() = Some(AddressInput {
                        text: String::new(),
                        selected: false,
                        search_only: true,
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
            }
        }
        if down && mods.alt_key() {
            if let Some(webview) = self.webview.borrow().as_ref() {
                match &event.logical_key {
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
        *self.current_url.borrow_mut() = url.to_string();
        self.update_title();
    }

    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        *self.page_title.borrow_mut() = title;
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
    Initial { waker: Waker, initial_url: Url },
    Running(Rc<Browser>),
}

impl ApplicationHandler<WakerEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let App::Initial { waker, initial_url } = self else {
            return;
        };
        let display_handle = event_loop.display_handle().expect("display indisponível");
        let window = event_loop
            .create_window(Window::default_attributes().with_title("Servo Rust Browser"))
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
            current_url: RefCell::new(initial_url.to_string()),
            page_title: RefCell::new(None),
            animating: Cell::new(false),
        });
        let webview = WebViewBuilder::new(&browser.servo, browser.rendering_context.clone())
            .url(initial_url.clone())
            .hidpi_scale_factor(Scale::new(browser.window.scale_factor() as f32))
            .delegate(browser.clone())
            .build();
        *browser.webview.borrow_mut() = Some(webview);
        browser.update_title();
        browser.servo.spin_event_loop();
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
                browser.handle_key(event);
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
