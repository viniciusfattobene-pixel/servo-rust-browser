# Servo Rust Browser

Navegador desktop experimental em Rust com o motor [Servo](https://servo.org/). Abre em uma página inicial local com busca Google em destaque e acessos de um clique para Google, Gmail, Maps e YouTube, sem recursos remotos para desenhar a interface. Também abre páginas HTTP/HTTPS, segue links, permite voltar e avançar e pesquisa na página pública do Google sem chave de API. Um selo no canto da página mostra **Project by: Vinicius Fattobene**. O código é aberto sob MPL 2.0.

## Instalar no Windows

Para testar a nova página inicial, baixe o [artefato temporário da VM Windows 0.1.1](https://github.com/viniciusfattobene-pixel/servo-rust-browser/actions/runs/51779284079/artifacts/17847663910), extraia o ZIP e execute `ServoRustBrowser-Setup-0.1.1-x64.exe`. A [Release pública 0.1.0](https://github.com/viniciusfattobene-pixel/servo-rust-browser/releases/tag/v0.1.0) é anterior às correções de segurança de backups. A VM compilou o executável otimizado e confirmou instalação, perfis, favoritos, backup, restauração e desinstalação. O instalador é experimental e o navegador ainda não tem assinatura de código própria.

Para compilar localmente por conta própria, use Rust 1.88+ e as [dependências do Servo para Windows](https://book.servo.org/building/windows.html):

```powershell
cargo run --release -- https://servo.org/
```

Sem argumento, o navegador abre a página inicial local com a busca Google e quatro acessos rápidos. O botão envia a consulta para `https://www.google.com/search`; digitar uma frase na entrada de endereço também pesquisa no Google. Esta integração só abre o site público: não lê a conta Google nem usa a API de busca.

## Controles

| Atalho | Ação |
| --- | --- |
| `Ctrl+L` | Digitar URL ou pesquisa no título da janela; `Enter` abre, `Esc` cancela |
| `Ctrl+K` | Pesquisar no Google |
| `Ctrl+R` | Recarregar |
| `Alt+Home` | Voltar à página inicial com busca Google |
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

## Segurança dos dados locais

Ao restaurar um JSON, o navegador agora exige IDs de perfil canônicos e únicos e URLs de favoritos HTTP/HTTPS válidas. O arquivo indicado em `--restore-data` é lido exatamente; um `.bak` ao lado não substitui silenciosamente o arquivo escolhido. Títulos recebidos de páginas e backups têm caracteres de controle e de direção removidos. Use o instalador corrigido acima ao importar backups de terceiros; a Release 0.1.0 não contém essas correções.

## Desempenho medido em VM

A página inicial é HTML/CSS local, sem recursos remotos. Na [execução Linux Ubuntu 24.04](https://github.com/viniciusfattobene-pixel/servo-rust-browser/actions/runs/51779451583), com Xvfb e OpenGL Mesa llvmpipe, três lançamentos com perfis novos na mesma VM deram:

| Medida do Servo Rust Browser 0.1.1 | 1ª | 2ª | 3ª | Mediana |
| --- | ---: | ---: | ---: | ---: |
| Título da página pronto | 218,3 ms | 221,7 ms | 120,6 ms | 218,3 ms |
| Primeiro quadro com conteúdo na tela | 1.620,5 ms | 509,2 ms | 412,3 ms | 509,2 ms |
| RSS do processo após a página aparecer | 258,9 MiB | 254,1 MiB | 255,5 MiB | 255,5 MiB |

A primeira abertura foi mais lenta que as seguintes na mesma VM. O RSS mede apenas o processo do navegador naquele instante. O [artefato Linux](https://github.com/viniciusfattobene-pixel/servo-rust-browser/actions/runs/51779451583/artifacts/17847896607) contém a captura real da página inicial em `servo-home-linux-vm.png` e uma busca pública do Google aberta no Servo em `servo-google-linux-vm.png`. O título recebido da página foi “servo browser - Google Search”; a captura do Google é um diagnóstico visual, não uma medida de tempo de carga.

O [benchmark/dom.html](benchmark/dom.html) mede criação, atualização, consulta de layout e remoção de 3.000 elementos em uma página local. Menos milissegundos é melhor. Na mesma execução Linux, a mediana de três rodadas foi:

| Navegador | Tempo mediano |
| --- | ---: |
| Chrome | 131,2 ms |
| Firefox | 113,0 ms |
| Servo Rust Browser 0.1.1 | 343,0 ms |
| Edge | sem resultado: falha no sandbox do Edge da VM |

Nesse microteste, o Servo foi cerca de 2,6 vezes mais lento que o Chrome. Os valores da [execução anterior](https://github.com/viniciusfattobene-pixel/servo-rust-browser/actions/runs/51628430089) vieram de outra VM e não demonstram ganho de desempenho com as mudanças visuais. O benchmark não mede velocidade geral, compatibilidade de sites ou pontuação Speedometer.

Na VM Windows, Chrome e Edge concluíram a página, mas o Servo não produziu resultado no benchmark gráfico desse runner. O [artefato Windows 0.1.1](https://github.com/viniciusfattobene-pixel/servo-rust-browser/actions/runs/51779284079/artifacts/17847663910) contém o instalador, os tempos dessa VM e o modelo visual. Não compare números de Windows e Linux entre si, pois os ambientes diferem.

## Estado e limites

Este protótipo tem uma janela e uma página por vez. A entrada de URL usa o título nativo da janela; [preview/index.html](preview/index.html) reproduz a página inicial em HTML para a captura da VM Windows; a moldura nativa da janela é desenhada pelo sistema operacional. Algumas páginas não funcionam no Servo atual ou podem impedir/remover o selo. Ainda faltam abas, downloads, interface de permissões e uma barra de endereço desenhada no aplicativo. O projeto não adiciona telemetria, autoatualização nem requisições próprias para o selo.

Os testes de navegação e dados locais ficam em [tests/navigation](tests/navigation): 20 testes passaram nas VMs. O instalador passou por testes de importação, backup, restauração e desinstalação em outra VM Windows. O artefato Windows 0.1.1 inclui uma captura do modelo visual em `modelo-interface-vm.png`. Essa imagem mostra a página inicial no Edge; as capturas da janela real do Servo, inclusive a busca Google, estão no artefato Linux acima.

## Base técnica

A janela, o contexto de renderização e o loop de eventos foram adaptados do exemplo [`winit_minimal.rs`](https://github.com/servo/servo/blob/v0.9.0/components/servo/examples/winit_minimal.rs) do Servo. Consulte a [licença MPL 2.0](LICENSE).
