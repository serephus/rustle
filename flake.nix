{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    crate2nix = {
      url = "github:nix-community/crate2nix";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.cachix.inputs.nixpkgs.follows = "nixpkgs";
    };
    nixit = {
      url = "github:serephus/nixit";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.flake-utils.follows = "flake-utils";
      inputs.rust-overlay.follows = "rust-overlay";
      inputs.crate2nix.follows = "crate2nix";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
      nixit,
      rust-overlay,
      crate2nix,
      ...
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
    in
    {
      githubRepositories.rustle = nixit.lib.githubRepository {
        owner = "serephus";
        name = "rustle";

        description = "Daily GitHub Rust trending repositories delivered to Telegram";
        homepage = "https://t.me/github_rust_daily_trends";
        topics = [
          "rust"
          "github"
          "telegram"
          "trending"
          "nix"
        ];
        visibility = "public";

        features = {
          wiki.enable = false;
          issues.enable = true;
          projects.enable = false;
          discussions.enable = false;
        };

        is_template = false;
        is_archived = false;

        pull = {
          merge.enable = true;
          squash.enable = false;
          rebase.enable = false;
          auto_merge = true;
          delete_branch_on_merge = true;
          update_branch = true;
        };

        actions = {
          enable = true;
          policy = "all";
          default_token_permissions = "read";
          allow_pr_approval = false;
        };

        rulesets = {
          default = {
            enforcement = "active";
            conditions.ref_name.include = [ "~DEFAULT_BRANCH" ];
            rules = [
              { type = "deletion"; }
              { type = "non_fast_forward"; }
            ];
          };
          pr = {
            enforcement = "active";
            bypass_actors = [
              {
                actor_id = 10562;
                actor_type = "integration";
                bypass_mode = "exempt";
              }
            ];
            conditions.ref_name.include = [ "~DEFAULT_BRANCH" ];
            rules = [
              {
                type = "required_status_checks";
                parameters = {
                  do_not_enforce_on_create = true;
                  strict_required_status_checks_policy = true;
                  required_status_checks = [
                    { "context" = "Nix Build"; }
                    { "context" = "ubuntu-latest-x86_64-unknown-linux-gnu-nightly"; }
                    { "context" = "ubuntu-latest-x86_64-unknown-linux-gnu-stable"; }
                    { "context" = "Mergify Merge Protections"; integration_id = 10562; }
                  ];
                };
              }
            ];
          };
        };
      };

      nixosModules.default =
        {
          config,
          lib,
          pkgs,
          ...
        }:
        let
          cfg = config.services.rustle;
          system = pkgs.stdenv.hostPlatform.system;
        in
        {
          options.services.rustle = {
            enable = lib.mkEnableOption "daily GitHub Rust trending report sent to Telegram";

            package = lib.mkOption {
              type = lib.types.package;
              default = self.packages.${system}.default;
              defaultText = lib.literalExpression "self.packages.${system}.default";
              description = "The rustle package to run.";
            };

            chatId = lib.mkOption {
              type = lib.types.str;
              description = "Telegram chat id (channel or group) that receives the report.";
              example = "@my_rust_channel";
            };

            botTokenFile = lib.mkOption {
              type = lib.types.path;
              description = ''
                Path to a file containing the Telegram bot token. The file is loaded as a
                systemd credential at runtime and is never copied into the Nix store.
              '';
              example = "/run/secrets/rustle-bot-token";
            };

            limit = lib.mkOption {
              type = lib.types.ints.positive;
              default = 10;
              description = "Maximum number of repositories to include in the report.";
            };

            proxy = lib.mkOption {
              type = lib.types.nullOr lib.types.str;
              default = null;
              description = ''
                Proxy URL used for Telegram API connections, for example
                `socks5://127.0.0.1:1080` or `http://proxy.example:8080`.
                HTTP, SOCKS4, SOCKS4A and SOCKS5 proxies are supported.
              '';
              example = "socks5://127.0.0.1:1080";
            };

            proxyFile = lib.mkOption {
              type = lib.types.nullOr lib.types.path;
              default = null;
              description = ''
                Path to a file containing the Telegram proxy URL. Useful when the
                proxy requires credentials. The file is loaded as a systemd
                credential at runtime and is never copied into the Nix store.
              '';
              example = "/run/secrets/rustle-proxy";
            };

            schedule = lib.mkOption {
              type = lib.types.str;
              default = "*-*-* 08:00:00";
              description = "systemd calendar expression for when the report is sent.";
            };
          };

          config = lib.mkIf cfg.enable {
            assertions = [
              {
                assertion = !(cfg.proxy != null && cfg.proxyFile != null);
                message = "services.rustle.proxy and services.rustle.proxyFile are mutually exclusive";
              }
            ];

            systemd.services.rustle = {
              description = "Send daily GitHub Rust trending repositories to Telegram";
              wants = [ "network-online.target" ];
              after = [ "network-online.target" ];
              serviceConfig = {
                Type = "oneshot";
                ExecStart = "${cfg.package}/bin/rustle";
                LoadCredential =
                  [ "telegram-bot-token:${cfg.botTokenFile}" ]
                  ++ lib.optional (cfg.proxyFile != null) "telegram-proxy:${cfg.proxyFile}";
                Environment =
                  [
                    "TELEGRAM_CHAT_ID=${cfg.chatId}"
                    "TELEGRAM_BOT_TOKEN_FILE=%d/telegram-bot-token"
                    "RUSTLE_LIMIT=${toString cfg.limit}"
                  ]
                  ++ lib.optional (cfg.proxy != null) "RUSTLE_TELEGRAM_PROXY=${cfg.proxy}"
                  ++ lib.optional (
                    cfg.proxyFile != null
                  ) "RUSTLE_TELEGRAM_PROXY_FILE=%d/telegram-proxy";
                DynamicUser = true;
                NoNewPrivileges = true;
                PrivateTmp = true;
                ProtectHome = true;
                ProtectSystem = "strict";
                # A failed run should not lose the day's report: keep retrying
                # until it succeeds, backing off from one minute to one hour.
                Restart = "on-failure";
                RestartSec = "1min";
                RestartSteps = 6;
                RestartMaxDelaySec = "1h";
              };
            };

            systemd.timers.rustle = {
              description = "Daily GitHub Rust trending report";
              wantedBy = [ "timers.target" ];
              timerConfig = {
                OnCalendar = cfg.schedule;
                Persistent = true;
                Unit = "rustle.service";
              };
            };
          };
        };
    }
    // flake-utils.lib.eachSystem systems (
      system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs {
          inherit system overlays;
        };
        rust = pkgs.rust-bin.stable.latest.default.override {
          extensions = [
            "rust-src"
            "rustfmt"
            "clippy"
            "rust-analyzer"
          ];
        };
        rustBuild = pkgs.rust-bin.stable.latest.minimal;

        cargoNix = pkgs.callPackage (crate2nix.tools.${system}.generatedCargoNix {
          name = "rust";
          src = ./.;
        }) {
          buildRustCrateForPkgs =
            pkgs':
            pkgs'.buildRustCrate.override {
              rustc = rustBuild;
              cargo = rustBuild;
            };
        };
      in
      {
        packages.default = cargoNix.rootCrate.build;
        defaultPackage = cargoNix.rootCrate.build;
        devShell =
          with pkgs;
          mkShell {
            name = "rustle";
            buildInputs = [ rust ];
          };
      }
    );
}
