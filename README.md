# rustle

Sends a daily Markdown report of GitHub's Rust trending repositories to a
Telegram channel through a bot.

## NixOS

Add the flake input:

```nix
{
  inputs.rustle.url = "github:serephus/rustle";
  inputs.rustle.inputs.nixpkgs.follows = "nixpkgs";
}
```

Import the module and enable the service:

```nix
{
  outputs = { nixpkgs, rustle, ... }: {
    nixosConfigurations.myhost = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux"; # x86_64-linux or aarch64-linux
      modules = [
        ./configuration.nix
        rustle.nixosModules.default
        {
          services.rustle = {
            enable = true;
            chatId = "@my_rust_channel";
            botTokenFile = "/run/secrets/rustle-bot-token";
            # limit = 10;
            # proxy = "socks5://127.0.0.1:1080";
            # proxyFile = "/run/secrets/rustle-proxy";
            # schedule = "*-*-* 08:00:00";
          };
        }
      ];
    };
  };
}
```

### Bot and token

1. Create a bot with [@BotFather](https://t.me/BotFather) and copy its token.
2. Add the bot to the target channel or group as an administrator.
3. Put the token in `botTokenFile`, for example with sops-nix or agenix. For a
   quick manual setup:

```sh
sudo install -d -m 0755 /run/secrets
printf '%s\n' '123456:ABC-DEF...' | sudo tee /run/secrets/rustle-bot-token >/dev/null
sudo chmod 600 /run/secrets/rustle-bot-token
```

`chatId` can be a public channel username (`@name`) or a numeric chat id. The
token file is loaded as a systemd credential, so it is never copied into the
Nix store.

### Apply and test

```sh
sudo nixos-rebuild switch --flake .#myhost
sudo systemctl start rustle.service
journalctl -u rustle.service
systemctl list-timers rustle.timer
```

The timer runs daily at 08:00 by default; change it with
`services.rustle.schedule`.

If a run fails, for example because the proxy or Telegram is temporarily
unreachable, systemd restarts it with exponential backoff, from one minute up
to one hour. It keeps retrying until the report is sent, so a transient outage
does not lose the day's report. A scheduled run does not start a second copy
while a retry is already in progress.

## Options

| Option | Default | Description |
| --- | --- | --- |
| `enable` | `false` | Enable the service and timer. |
| `chatId` | required | Telegram channel/group to send to. |
| `botTokenFile` | required | File containing the bot token. |
| `limit` | `10` | Number of repositories per report. |
| `proxy` | `null` | Proxy URL for Telegram connections (HTTP or SOCKS). |
| `proxyFile` | `null` | File containing the Telegram proxy URL, for credentialed proxies. |
| `schedule` | `*-*-* 08:00:00` | systemd calendar expression. |

`proxy` and `proxyFile` are mutually exclusive. The proxy only applies to
Telegram API requests; the GitHub trending page is fetched directly.
