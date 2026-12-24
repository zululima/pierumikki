# pierumikki

Lets the farts from a microphone on your chair into a Signal call on Linux, beside your voice, and
keeps everything else that microphone hears out.

A small service in Rust listens to a wireless microphone on the chair, scores the sound with
Google's YAMNet and plays what it takes for a fart into a PipeWire mix, 1.3 seconds late, since the
model has to hear the sound first. It all runs on your computer, and the microphone is on only
while a program, such as Signal, records the mix.

How many clips of [FSD50K](https://huggingface.co/datasets/Fhrozen/FSD50k)'s evaluation set it let
something through from, at most 10 seconds of each:

| Farts | Speech | Typing | Squeaks | Laughter | Coughs | Other sounds |
| --- | --- | --- | --- | --- | --- | --- |
| 86 of 97 | 5 of 90 | 2 of 59 | 4 of 60 | 3 of 38 | 1 of 29 | 7 of 120 |

It opens and closes the microphone and does not separate sounds, so talking over a fart is heard
with it.

[src/installing.md](src/installing.md) says what it needs and how to install, tune or remove it.
The code is under [AGPL-3.0-or-later](LICENSE), the text under [CC BY-SA 4.0](LICENSE-PROSE) and
the model, `src/yamnet.onnx`, under [Apache 2.0](src/LICENSE-YAMNET), converted from Google's by
[audiomagic](https://huggingface.co/audiomagic/yamnet-onnx).
