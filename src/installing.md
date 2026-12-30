# Installing pierumikki

It needs Linux with PipeWire and WirePlumber, and for the build Rust, Clang and PipeWire's headers.
On Arch Linux those are the packages `rust`, `clang` and `libpipewire`.

## The mix it plays into

pierumikki makes no microphone of its own. It plays into a sink whose sound comes out of a source,
and the program in the call records that source. PipeWire's loopback module makes such a pair, and
the names pierumikki looks for are `call_mix` for the sink and `call_mic` for the source. `--into`
and `--while` in the service's `ExecStart` line take other names, and `--while` can be given once
for each source that turns the microphone on while something records it.

## What goes where

| What | Where | From |
| --- | --- | --- |
| The program, with the model inside, 42 MB | `~/.local/bin/pierumikki` | the build |
| The service | `~/.config/systemd/user/pierumikki.service` | `src/pierumikki.service` |

From a clone of this repository:

```bash
cargo build --release --manifest-path src/Cargo.toml \
  && install -Dm755 src/target/release/pierumikki ~/.local/bin/pierumikki \
  && install -Dm644 src/pierumikki.service ~/.config/systemd/user/pierumikki.service \
  && systemctl --user daemon-reload \
  && systemctl --user enable --now pierumikki.service
```

## The microphone

Without options it takes the first USB microphone whose name holds one of the words in
`LIKELY_MICS` in `src/main.rs`, and waits until one is plugged in. `--mic <text>` picks another by a
part of its name. The log names the microphone it took and each time it opened:

```bash
journalctl --user -u pierumikki.service -n 30
```

Each sound that scores as a fart gets a line with its scores and level. The sound itself is never
saved, unless you ask for it as the next part says.

## Saving a fart it missed

With `--keep <folder>` on the `ExecStart` line it holds the microphone's last 2 minutes in memory and
writes them to that folder only when it gets the signal `SIGUSR1`:

```bash
systemctl --user kill --signal=SIGUSR1 --kill-whom=main pierumikki.service
```

The `.wav` file, named by the time in Unix seconds, holds everything the microphone heard, talk
included, and only your user can read it. The `.tsv` file beside it has the level and scores of each
quarter second, those of the sounds that were too quiet to be scored live too. Nothing is kept from
before the microphone last turned on. Without `--keep` the signal saves nothing.

## Trying it without being heard

With `--silent` on the `ExecStart` line it listens and logs as usual, but plays only silence into
the call.

## Tuning

`Tuning` in `src/detector.rs` holds the score a fart needs and how loud it has to be. `src/examples/clips.rs` runs the
detector over recordings, raw 32-bit float at 16 kHz in mono, and prints what it would let through.

## Removing it

```bash
systemctl --user disable --now pierumikki.service \
  && rm ~/.config/systemd/user/pierumikki.service ~/.local/bin/pierumikki
```
