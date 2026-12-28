![pierumikki: lets only the farts from your chair microphone into a Signal call](src/assets/banner.png)

A service for Linux that listens to a wireless microphone on your chair and plays only the farts into your call, beside your voice and 1.3 seconds late. Google's YAMNet picks them out on your own computer, and the microphone is on only while a program, such as Signal, records the mix.

On recordings it let something through from 86 of 97 farts and 5 of 90 clips of speech, as [src/accuracy.md](src/accuracy.md) shows. On a real chair microphone no fart has been tried. In its first call it opened 17 times in 75 seconds, at least 5 of them wrongly.

[src/installing.md](src/installing.md) says what it needs and how to install, tune or remove it. The code is under [AGPL-3.0-or-later](LICENSE), the text under [CC BY-SA 4.0](LICENSE-PROSE) and the model under [Apache 2.0](src/LICENSE-YAMNET).
