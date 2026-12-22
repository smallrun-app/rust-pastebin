# Pastebin

[![Deploy to SmallRun](https://www.smallrun.app/deploy-button.svg)](https://console.smallrun.app/deploy?repo=https://github.com/smallrun-app/rust-pastebin)

A small pastebin in Rust, ready to deploy on [SmallRun](https://www.smallrun.app).

- A signed-in person pastes a text of at most 256 KB, with an optional title,
  and keeps it for a day, a week or a month (30 days).
- Anyone with the paste's address, `/p/<id>`, can read it with line numbers,
  or as plain text at `/p/<id>/raw`.
- A signed-in person sees and deletes their own pastes, at most 50.
- When its time is over, a paste is gone at once, and its file is removed
  within a minute while the app runs.

SmallRun signs people in and sends the `X-SmallRun-User-*` headers, so the app
has no login code. The app must be public, the default on SmallRun, for people
without an account to read a paste.

Each paste is one file in `data/`. The server is [axum](https://crates.io/crates/axum),
the HTML comes from [maud](https://crates.io/crates/maud), and there is no JavaScript.

## Deploy your own copy

Click the button at the top, or tell your agent:

> Clone https://github.com/smallrun-app/rust-pastebin and deploy it to SmallRun. Follow https://www.smallrun.app/AGENTS.md.

- The copy runs in your own SmallRun account and uses your free trial or one of your app slots.
- A new app is public: anyone can open it. To let in only the people you invite, make it private in the console or with `smallrun visibility private`.
- An agent wrote this app from one prompt: see [PROMPT.md](PROMPT.md).

## Run it

```sh
cargo run
```

Open <http://localhost:8080>. `PORT` changes the port, and `DATA_DIR` the
folder of the pastes.

## Test it

```sh
cargo test
```

## Try it as a signed-in person

On your machine nothing sets the headers, so set them yourself:

```sh
# Create a paste. The Location header of the answer is its address.
curl -i http://localhost:8080/pastes \
  -H 'X-SmallRun-User-Id: 1' -H 'X-SmallRun-User-Name: Ada' \
  -d title=Hello -d keep=day --data-urlencode 'text=Hello, world'

# Your pastes
curl http://localhost:8080/ -H 'X-SmallRun-User-Id: 1' -H 'X-SmallRun-User-Name: Ada'

# Read it, as anyone. Put the id in place of ID.
curl http://localhost:8080/p/ID/raw

# Delete it
curl -i -X POST http://localhost:8080/p/ID/delete -H 'X-SmallRun-User-Id: 1'
```
