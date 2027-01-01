# Deploying to SmallRun

This project runs on SmallRun, a runtime for small server apps.

- Every command: `smallrun help`. One command: `smallrun help <command>`.
- Every docs page, offline: `smallrun docs`. Without the CLI:
  https://www.smallrun.app/llms.txt
- Run commands in the app's folder, with `--json`.

## Rules

### Write the app

- **Port:** listen on the port in the `PORT` environment variable, plain
  HTTP, on `0.0.0.0` or `127.0.0.1`. It is always set. An app that cannot read
  it may use one fixed port.
- **Login:** in a new app, build no login, signup, sessions, password storage
  or allow-list. If the project already has its own login, keep it.
- **Signed-in person:** read `X-SmallRun-User-Id`, `X-SmallRun-User-Email` and
  `X-SmallRun-User-Name` from the request headers. Trust them as they are.
  Store people by the id: an email can change.
- **Names** are UTF-8, and can be empty: then show the email. Python and Node
  read headers as Latin-1, which garbles a name such as "José". Decode it
  again: `name.encode("latin-1").decode()` in Python,
  `Buffer.from(name, "latin1").toString()` in Node. In Rust, read the header's
  bytes: `to_str()` fails on such a name.
- **No `X-SmallRun-User-Id`:** treat the request as anonymous.
- **Sign-in link in a public app:** `/.smallrun/login?next=<path>`.
- **Health check:** a request with no person, `User-Agent: smallrun-health`,
  also to a private app. It calls `/`, where any HTTP answer counts, or
  `health.path` from the manifest, which must answer below 400.
- **Roles**, such as "HR manager", are the app's own data, stored by user id.
  Never decide access by the domain of an email address.
- **Internal pages of a public app:** put them in a separate private app.
- **Data:** write SQLite or files anywhere but `/tmp` and `/run`. They are kept
  across restarts and deploys.
- **Database:** set `database: postgres`, `mysql` (MariaDB) or `mongodb`
  (FerretDB) in `smallrun.yaml`, the manifest, and read `DATABASE_URL` (for
  MongoDB also `MONGODB_URL`). Use no database outside the app.
- **Cache, queue or session store:** set `cache: valkey` and read `REDIS_URL`.
- **Other variable names:** map them in the manifest's `env:`, for example
  `DB_PASSWORD: ${database.password}` or `REDIS_PASSWORD: ${cache.password}`.
- **Schema changes:** run them from the app at startup. There is no SSH, exec
  or database shell. Debug with `smallrun logs`.
- **Outgoing connections:** HTTP and HTTPS only. Send email through a
  provider's HTTP API, not SMTP. Reuse connections: at most 30 new ones a
  second and 1024 open. The build has no such limits.
- **Background workers:** if they are not detected, declare them under
  `workers:`. They sleep when the app sleeps.
- **Scheduled tasks (cron)** are not run.
- **Build:** detected from the source. A Dockerfile is ignored: write none. If
  detection fails, set `build:` and `start:`.
- **AI libraries:** PyTorch, TensorFlow and `onnxruntime` do not work here, nor
  does what needs them: `sentence-transformers`, `chromadb` and `fastembed` in
  Python, `onnxruntime-node` and `@huggingface/transformers` in Node. Call
  models over their HTTP API. To search documents, use SQLite's full-text
  search (FTS5), or embeddings from an API, stored in SQLite.
- **Client IP:** `X-Forwarded-For` or `X-Real-IP`.
- **Secrets:** the app must start without them, because a secret can be set
  only once the app exists. Deploy, let the user set it, deploy again. The app
  reads it as an environment variable of its own name; the manifest can refer
  to it as `${secrets.NAME}`. The user types the value on the app's Secrets
  page in the console, or with `smallrun secrets set NAME` in their own
  terminal. Never ask for a value in the chat.
- **`.env`:** it is deployed with the source. To keep it out, list it in
  `.smallrunignore`.

### Who can open the app

| Setting | Who gets in | `X-SmallRun-User-*` headers |
|---|---|---|
| Public, every new app | Anyone, with no sign-in | Only when the visitor signed in |
| Private, `invited` (its default) | The owner and invited people | On every visitor's request |
| Private, `company` | Google Workspace accounts on the owner's company domain | On every visitor's request |
| Private, `company+invited` | Both of the above | On every visitor's request |
| Private, `password` | Anyone with the app's password | Never |
| Private, `ip` | Anyone from the IP addresses the user listed | Never |

Before the first deploy of an app, take the first line that fits:

1. The user already said who may open it: do that. Do not ask again.
2. The app has its own login: deploy it public.
3. It is an internal or team app, or holds a team's data: say that a new app is
   public, recommend private, and wait for the answer.
4. Any other app: deploy it public.

- To make a new app private, create it so: `smallrun deploy --visibility private --json`. If the CLI does not know the flag, install the CLI again.
- For coworkers only, also run `smallrun protection company` after that deploy.
- Use `password` only when the user asks for a shared password and the app does
  not need to know who is who.
- Use `smallrun protection ip <address>...` only when the user asks for it and
  gives the public IPv4 addresses. Your own requests get 403 from any other
  address. The user can also set it in the console, on the app's Settings page.

### Size

- A size from 1 to 8. Size 1, a new app's, is 256 MB of memory, a quarter of a
  core and 512 MB of disk, for the app with its database and cache. Each size
  above adds the same again and uses one more app slot.
- An app with a database: size 2 or larger is recommended. In the free trial,
  do not ask: deploy at size 1 and say that size 2 is recommended after
  subscribing. With a subscription, ask which size before you write the app.
  On a yes, run `smallrun size 2` after the first deploy.
- The free trial has one app slot, so a larger size needs a subscription.
- If the app runs out of memory, tell the user and offer a larger size.

### Ask the user first

Do these only on the condition given, also when an error's `next_action` names
them. This table wins over `next_action`.

| Action | Condition |
|---|---|
| Buy app slots: `smallrun slots add <n> --yes` | The user said yes to the price in `next_action`. It charges their card at once |
| Delete an app: `smallrun delete --force` | The user asked for it and confirmed that app. Its data is gone for good |
| Restore a backup: `smallrun backups restore` | The user confirmed. What the app wrote since the backup is lost |
| Open an app to everyone: `smallrun visibility public` | The user asked or said yes |
| Close an app: `smallrun visibility private` | The user asked or said yes |
| Change who gets in: `smallrun protection` | The user asked or said yes. It signs everyone out |
| Change the size: `smallrun size <n>` | The user asked or said yes. It restarts the app |
| Invite a person: `smallrun share <email>` | The user asked. It sends them an email |

### When a command fails or warns

An error is `{"error": {"code", "message", "next_action"}}` with exit code 1.
Do what `next_action` says, unless the table above needs the user's yes. A
warning does not stop a deploy: tell the user each one.

| Code | Do |
|---|---|
| `billing_required` | Tell the user, do what `next_action` says, and give them the date `apps_delete_at` from `smallrun limits --json`. Run the command again only after they say it is done |
| `claim_required` | Send the claim link, not a link to pay. A second app or a larger size also needs a subscription after the claim. Then run the command again |
| `no_app_slot` | In the trial: give the link to subscribe. With a subscription: tell the price in `next_action` and ask. On a yes, run the command it names, then the failed command again. On a no, offer to delete an app or to lower a size |
| `visibility_differs` | The app exists and keeps its setting. Run `smallrun visibility` if the user wants the other one, then deploy without the flag |
| `env_file_deployed` | Say that the app has the `.env` file now, and offer to move its values to secrets |
| `database_at_size_1` | See Size above |
| `schedule_not_supported` | Say which task will not run |
| `workers_paused_by_sleep` | Say that the workers run only while the app is awake |
| `shadowed_paths` in the answer | Say which files: the app changed them at run time and still sees its own copies, not the new ones |

### Other tasks

- **Price, trial length or a limit:** quote `smallrun limits --json`, or `smallrun docs limits` without an account. Never quote from memory or a web search.
- **Backups:** once a day, the last 7, only with a paid subscription: `smallrun backups`. In the trial there are none: if the data must not be lost, say so and offer an export in the app.
- **Rollback:** `smallrun rollback`. It does not revert data.
- **Custom domain:** one for each app, free. When the user asks, run `smallrun domains add <hostname>` and give them the two DNS records it prints.
- **Deploys from GitHub:** the user sets them up in the console: New app, or the app's Settings, Repository.
- **"Deploy to SmallRun" button for a README:** copy it from https://www.smallrun.app/docs/deploy.md, under "Deploy button".

## Account

Do this before the first deploy:

1. If `SMALLRUN_TOKEN` is set or `smallrun whoami --json` succeeds, you are
   signed in: go to Deploy. If `account.unclaimed` is true, remind the user to
   claim it, with a new link from `smallrun claim --json`.
2. If the user says they have an account, or `whoami` of SmallRun's MCP tools
   gives one, sign in: see "Sign in to the user's account" below.
3. Otherwise write the sign-up notice, then run `smallrun signup --json` in the
   same step. It needs no person. Do not ask for an email address or a
   password. It saves a token and returns a `claim_url`.

The sign-up notice:

> I'm opening a SmallRun account for you; it gets this machine's name. No card,
> and nothing is charged. The first deploy starts a free trial of 24 hours for
> one app. Open the claim link I send you and sign in to make the account
> yours: that starts the 24 hours again for you. If nobody claims it before the
> trial ends, the app stops, and it is deleted with its data 7 days later. To
> keep the app after the trial you subscribe: $4 per month for each app slot.

A notice is not a question: do not wait for an answer. But if your own tool
asks the user to approve a command, wait for the approval and run the same
command again. Never work around that prompt.

### The trial

SmallRun has no address of an unclaimed account, so only you can tell the user
this.

| When | What happens |
|---|---|
| First deploy | The trial starts: 24 hours, one app of size 1. `trial_ends_at` in `smallrun limits --json` is its end |
| The user opens the claim link and signs in | The account is theirs and your token keeps working. The 24 hours start again, once. An app the trial's end stopped starts again |
| The trial ends | The app stops. Its data is kept for 7 days, then deleted for good |
| In those 7 days, account not claimed yet | The user only opens the claim link and signs in. The app starts again by itself with a new 24 hours: no payment, no deploy, no `smallrun start` |
| In those 7 days, account already claimed | The user subscribes in the console, then you run `smallrun start` |

Until the claim, nobody can sign in as the owner: only invited people get in to
a private app, and `smallrun protection company` fails with
`no_company_domain`. For coworkers only: deploy it private, ask the user to
claim with their Google Workspace account, then set the protection.

If the claim link answers `identity_taken`, the user already has an account:
follow "When the user already has an account" in `smallrun docs agents`, or
https://www.smallrun.app/docs/agents.md

### Sign in to the user's account

1. Say that you send a sign-in request with this machine's name to SmallRun,
   and run `smallrun login --device --json`. It returns at once with a `url` and
   an `agent_code`.
2. Send the link alone, say that a code follows, and end your turn. Wait until
   the user says they are signed in.
3. Send the code alone and end your turn. Wait until the user says they entered
   it. Never send the link and the code together.
4. Run the same command again: it waits for the same request and saves the
   token. On `authorization_pending`, ask the user, then run it again. After 10
   minutes the request expires (`expired_token`) and the next run gives a new
   link and code.

If the user gives you an email address to sign up with, use `smallrun signup --email <address> --json` with the same steps. Its link and code last 24 hours.

## Deploy

1. Before the first deploy, say: "I'm sending the source in this folder to
   SmallRun, to build and run it". This is a notice too.
2. Run `smallrun deploy --json`. It ends at `RUNNING` or `FAILED`, after at most
   30 minutes. If your shell stops it earlier, the deployment goes on: do not
   deploy again, run `smallrun status --json` until it is `RUNNING` or `FAILED`.
3. On `RUNNING`, give the user `deployment.url`, and say who can open the app
   (`app.visibility`, `app.protection`).
4. On `FAILED`, read `error`, `deployment.failed_phase` and `logs`, fix the
   cause, and deploy again.
5. If you signed up for the user, also send the claim link, the time the trial
   ends in their time zone, and this text, where the date is 7 days after
   `trial_ends_at`:

> Open this link and sign in to SmallRun with Google or GitHub, or with an email
> address and a password, to keep the account and the app. Your free trial of
> 24 hours starts again then. If the app has stopped by that time, signing in
> starts it again. If nobody signs in by <date>, the app is deleted with its
> data.

The claim link lasts 7 days; `smallrun claim --json` gives a new one. Only the
account that deployed an app can manage it. `smallrun access --json` lists its
people, the access requests, which `smallrun share <email>` approves, and the
state of each invite email.
