# fprint-tui

An interactive terminal application for managing the ten `fprintd` fingerprint slots of the current user on the default fingerprint reader.

## Keybindings

- `←`/`→` or `h`/`l`: Left Hand ↔ Right Hand
- `↑`/`↓` or `j`/`k`: Thumb ↔ Little finger
- `Enter` / `e`: Enroll (empty slot) or Re-enroll (enrolled slot)
- `v`: Verify selected finger
- `V`: Verify any enrolled finger
- `d`: Delete selected finger (inline confirm, default Cancel)
- `D`: Delete all enrolled fingers (inline confirm, default Cancel)
- `R`: Refresh / reconnect from `fprintd`
- `Esc`: Cancel active scan or close modal
- `q` / `Ctrl+C`: Exit cleanly (stops any active scan and releases the reader claim)

## CLI Flags

- `--help`, `-h`: Show help
- `--version`, `-V`: Show version

## Nix Flake

```nix
{
  inputs.fprint-tui.url = "github:<owner>/fprint-tui";
}
```

Then include `inputs.fprint-tui.packages.${system}.default` in your `environment.systemPackages` or `home.packages`.

## Development

```bash
cargo test
cargo clippy --all-targets
nix build
```

## License

MIT
