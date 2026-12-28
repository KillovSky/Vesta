# Vesta

Plugin em Rust para a [Iris](https://github.com/KillovSky/Iris) 2.0. Roda em um processo separado, recebe as mensagens por Socket.IO e usa os recursos da Iris pela API REST.

## Requisitos

- Rust 1.85 ou superior (testado com 1.91) e OpenSSL de desenvolvimento (`libssl-dev` e `pkg-config` no Debian/Ubuntu).
- Iris 2.0 em execução, com o plugin `iris/terminal` ativo (porta HTTP 3000 por padrão).

## Uso

1. Em `settings/config.json`, preencha `commands.owners` com o seu número (DDI e DDD, só dígitos).
2. Informe a `secretKey` da Iris em `IRIS_PASSWORD`. Se o usuário não for `User`, defina `IRIS_USERNAME`.
3. Dentro desta pasta:

```bash
export IRIS_PASSWORD='sua-senha'
cargo run --release
```

Envie `!rsping` em um chat para testar.

## Comandos

| Comando | O que faz |
|---|---|
| `!rsmenu` | Lista os comandos |
| `!rsping` | Reage e responde |
| `!rsenv` | Mostra os dados da mensagem |
| `!rsgrupo` | Resumo do grupo |
| `!rsapi <ação> {json}` | Qualquer ação do catálogo (somente donos) |

## Criando um comando

```rust
// src/commands/general.rs
pub fn hello(client: &Client, message: &Message) -> Result<()> {
    client.reply(message, &format!("Olá, {}!", message.sender_name))
}

// uma linha na tabela COMMANDS, em src/commands/mod.rs
Command { name: "ola", owner_only: false, run: general::hello },
```

Os recursos da Iris são chamadas do catálogo:

```rust
client.api("presence", json!({ "chatId": message.chat_id, "presence": "composing" }))?;
```

Ações, parâmetros e configuração: [docs/PARAMETROS.md](docs/PARAMETROS.md). Conexão: [docs/PROTOCOLO.md](docs/PROTOCOLO.md).

## Estrutura

```
src/main.rs        fila e threads de trabalho
src/config.rs      configuração
src/update.rs      verificação de versão
src/iris/          cliente REST, eventos Socket.IO e mensagem
src/commands/      tabela de comandos
settings/   configuração e catálogo de ações
docs/       referência
```

## Segurança

Ações administrativas exigem `permissions.admin`; o shell no servidor da Iris exige `permissions.exec`. Ambas vêm desligadas. Fora de `localhost`, use HTTPS.

## Licença

MIT. Veja [LICENSE](LICENSE).
