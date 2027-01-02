![pierumikki's log in a terminal: a sound scored 0.99 as a fart, then the way to the call opened twice](src/assets/screenshot.png)

A service for Linux that listens to a wireless microphone on your chair and plays only the farts into your call, beside your voice and 1.4 seconds late. Google's YAMNet picks them out on your own computer, and the microphone is on only while a program, such as Signal, records the mix.

On recordings it let something through from 77 of 97 farts and 1 of 87 clips of speech, as [src/accuracy.md](src/accuracy.md) shows. On a real chair it has recognised four farts, but this version ignores two of them as too quiet, and some coughs still get through.

[src/installing.md](src/installing.md) says what it needs and how to install, tune or remove it. The code is under [AGPL-3.0-or-later](LICENSE), the text under [CC BY-SA 4.0](LICENSE-PROSE) and the model under [Apache 2.0](src/LICENSE-YAMNET).
