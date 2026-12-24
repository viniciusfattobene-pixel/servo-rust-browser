# Servo Rust Browser

Um navegador desktop experimental em Rust usando o motor [Servo](https://servo.org/). O código desta primeira versão implementa abertura de páginas HTTP/HTTPS, links, rolagem, entrada em páginas, histórico e pesquisa no Google. A interface atual usa o título nativo da janela para digitar endereços e injeta um selo visual no canto inferior direito com o crédito **Project by: Vinicius Fattobene**. A compilação completa da janela ainda não foi concluída neste ambiente; veja a verificação abaixo.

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

Este é um protótipo de uma janela e uma página por vez. Ainda faltam abas, downloads, gerenciamento de permissões e uma barra de endereço desenhada na janela. O selo é adicionado às páginas pelo Servo, sem fazer requisições próprias; algumas páginas podem impedir sua exibição ou removê-lo. O campo de endereço usa a janela nativa para que a página visitada não tenha acesso ao texto digitado nele. Alguns sites podem falhar por limitações atuais do Servo. Não há telemetria adicionada por este projeto. A dependência do Servo seleciona apenas os recursos necessários para esta fase, sem devtools nem multiprocessamento.

O arquivo [preview/index.html](preview/index.html) mostra um **modelo visual** da barra de navegação e da página inicial pretendidas. Ele é independente do aplicativo Rust e não deve ser interpretado como captura da janela Servo já funcionando.

A pesquisa abre a página pública `https://www.google.com/search?q=...`. Não usa API, chave ou coleta automática de resultados. O Google pode exibir consentimento ou verificações, e o Servo ainda pode ter falhas de compatibilidade com a página.

## Verificação desta versão

- `cargo test --manifest-path tests/navigation/Cargo.toml --offline --locked`: **5 testes passaram** (codificação da pesquisa, URL explícita, domínio sem esquema, busca forçada e rejeição de `file://`). Esse alvo reutiliza o arquivo real `src/navigation.rs` sem compilar todo o motor Servo.
- `node --check src/badge.js`: sintaxe válida.
- `rustfmt --check` nos arquivos Rust: formato verificado.
- `cargo metadata --offline --locked --no-deps` validou o manifesto e o lockfile.
- Uma requisição de teste a `https://www.google.com/search?q=rust+servo` respondeu HTTP 200 sem chave de API. Isso não valida a compatibilidade da página com Servo.
- A primeira tentativa de `cargo check` completo foi interrompida após forte paginação de memória no Windows. A segunda tentativa, com um único compilador e menos recursos do Servo, foi interrompida antes da compilação porque a RAM livre caiu novamente para cerca de 0,6 GB. **Ainda não há executável validado nem medição de RAM ou velocidade da janela.**

Uma comparação futura com outros navegadores deve usar as mesmas páginas, o mesmo tempo de espera e métricas do processo inteiro.

## Base técnica e licença

A criação da janela, do contexto de renderização e do loop de eventos foi adaptada do exemplo [`winit_minimal.rs`](https://github.com/servo/servo/blob/v0.9.0/components/servo/examples/winit_minimal.rs) do Servo. Código sob a [Mozilla Public License 2.0](LICENSE).
