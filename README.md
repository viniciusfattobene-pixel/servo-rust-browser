# Servo Rust Browser

Navegador desktop experimental em Rust com o motor [Servo](https://servo.org/). Abre páginas HTTP/HTTPS, segue links, permite voltar e avançar e pesquisa na página pública do Google sem chave de API. Um selo no canto da página mostra **Project by: Vinicius Fattobene**. O código é aberto sob MPL 2.0.

## Instalar no Windows

O fluxo [Windows VM validation](.github/workflows/windows-vm.yml) compila a versão otimizada, gera um instalador com Inno Setup e publica o instalador como artefato da execução no GitHub Actions. Baixe o artefato `windows-vm-results` da execução bem-sucedida mais recente. O instalador é experimental; ainda não há assinatura de código do próprio navegador.

Para compilar localmente por conta própria, use Rust 1.88+ e as [dependências do Servo para Windows](https://book.servo.org/building/windows.html):

```powershell
cargo run --release -- https://servo.org/
```

Sem argumento, o navegador abre `https://www.google.com/`. Digitar uma frase na entrada de endereço faz uma pesquisa no Google. Esta integração só abre o site público: não lê a conta Google nem usa a API de busca.

## Controles

| Atalho | Ação |
| --- | --- |
| `Ctrl+L` | Digitar URL ou pesquisa no título da janela; `Enter` abre, `Esc` cancela |
| `Ctrl+K` | Pesquisar no Google |
| `Ctrl+R` | Recarregar |
| `Alt+←` / `Alt+→` | Voltar / avançar |
| `Ctrl+D` | Salvar a página atual nos favoritos |
| `Ctrl+Alt+D` | Remover a página atual dos favoritos |
| `Ctrl+B` | Mostrar favoritos do perfil atual |
| `Ctrl+Shift+N` | Criar perfil local |
| `Ctrl+Shift+P` | Alternar para o próximo perfil |
| `Ctrl+Shift+U` | Mostrar perfis locais |

Cada perfil guarda seus favoritos e dados dos sites em uma pasta separada. O app salva perfis e favoritos em `%LOCALAPPDATA%\ServoRustBrowser\browser-data.json` no Windows. Para testar com outra pasta, defina `SERVO_BROWSER_DATA_DIR` antes de abrir o app.

## Trazer favoritos do Chrome ou de outro navegador

Exporte os favoritos do navegador de origem para um arquivo **HTML**. Depois execute o comando abaixo na pasta do programa; a importação acrescenta URLs válidas HTTP/HTTPS ao perfil ativo e ignora duplicatas.

```powershell
.\servo-rust-browser.exe --import-bookmarks "C:\caminho\favoritos.html"
```

Comandos de backup e transferência **local**:

```powershell
.\servo-rust-browser.exe --export-bookmarks "C:\caminho\favoritos-exportados.html"
.\servo-rust-browser.exe --backup-data "C:\caminho\backup.json"
.\servo-rust-browser.exe --restore-data "C:\caminho\backup.json"
.\servo-rust-browser.exe --list-profiles
```

O HTML exportado contém os favoritos do perfil ativo. O JSON de backup contém todos os perfis e favoritos, mas não inclui cookies, senhas nem histórico. Guarde o backup em local seguro porque os URLs podem revelar interesses pessoais. Não há login Google nem sincronização online nesta versão.

## Benchmark

O arquivo [benchmark/dom.html](benchmark/dom.html) mede, em uma página local, a criação, atualização, consulta de layout e remoção de 3.000 elementos. [benchmark/run-windows.ps1](benchmark/run-windows.ps1) executa três rodadas nos navegadores disponíveis na VM e grava `benchmark-results.csv` no artefato do GitHub Actions. Menos milissegundos é melhor. Esta é uma **microcomparação de DOM**; não representa tempo de abertura, uso de RAM, compatibilidade de sites ou pontuação Speedometer. Versões e medianas serão publicadas aqui somente após uma execução válida na VM.

## Estado e limites

Este protótipo tem uma janela e uma página por vez. A entrada de URL usa o título nativo da janela; [preview/index.html](preview/index.html) é um modelo visual da interface pretendida, separado da janela Rust. Algumas páginas não funcionam no Servo atual ou podem impedir/remover o selo. Ainda faltam abas, downloads, interface de permissões e uma barra de endereço desenhada no aplicativo. O projeto não adiciona telemetria, autoatualização nem requisições próprias para o selo.

Os testes de navegação e dados locais ficam em [tests/navigation](tests/navigation). O fluxo da VM compila o executável, testa importação, backup, restauração e desinstalação, executa a microcomparação local e captura o modelo visual. Até a primeira execução bem-sucedida desse fluxo, o instalador e os resultados da VM devem ser considerados pendentes.

## Base técnica

A janela, o contexto de renderização e o loop de eventos foram adaptados do exemplo [`winit_minimal.rs`](https://github.com/servo/servo/blob/v0.9.0/components/servo/examples/winit_minimal.rs) do Servo. Consulte a [licença MPL 2.0](LICENSE).
