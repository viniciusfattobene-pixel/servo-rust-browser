# Servo Rust Browser

Um navegador desktop experimental em Rust usando o motor [Servo](https://servo.org/). Esta primeira versão abre páginas HTTP/HTTPS, permite seguir links, rolar, digitar em páginas, navegar pelo histórico e pesquisar no Google. A entrada de endereço aparece no título da janela enquanto a interface gráfica evolui.

## Executar

Requer Rust 1.88+ e as [dependências de compilação do Servo](https://book.servo.org/building/windows.html) no Windows. A primeira compilação baixa e compila muitas bibliotecas; reserve tempo e espaço em disco. O projeto usa `servo = 0.9.0` do crates.io.

```powershell
cargo run --release -- https://servo.org/
```

Sem argumento, abre `https://www.google.com/`. URLs sem esquema recebem `https://`. Uma frase digitada no campo de endereço vira uma pesquisa no Google.

## Controles

| Atalho | Ação |
| --- | --- |
| `Ctrl+L` | Digitar URL ou pesquisa no título da janela; `Enter` abre, `Esc` cancela |
| `Ctrl+K` | Pesquisar no Google, mesmo que o texto pareça um domínio |
| `Ctrl+R` | Recarregar |
| `Alt+←` / `Alt+→` | Voltar / avançar |
| Mouse | Clicar em links e rolar |

## Estado do projeto

Este é um protótipo de uma janela e uma página por vez. Ainda faltam abas, downloads, gerenciamento de permissões e uma barra de endereço desenhada na janela. Alguns sites podem falhar por limitações atuais do Servo. Não há telemetria adicionada por este projeto.

A pesquisa abre a página pública `https://www.google.com/search?q=...`. Não usa API, chave ou coleta automática de resultados. O Google pode exibir consentimento ou verificações, e o Servo ainda pode ter falhas de compatibilidade com a página.

Este projeto **não** possui medições de RAM ou velocidade. A comparação com outros navegadores deve usar as mesmas páginas, o mesmo tempo de espera e métricas do processo inteiro.

## Base técnica e licença

A criação da janela, do contexto de renderização e do loop de eventos foi adaptada do exemplo [`winit_minimal.rs`](https://github.com/servo/servo/blob/v0.9.0/components/servo/examples/winit_minimal.rs) do Servo. Código sob a [Mozilla Public License 2.0](LICENSE).
