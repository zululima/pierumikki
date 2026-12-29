# What gets through

How many clips of the evaluation set of [FSD50K](https://huggingface.co/datasets/Fhrozen/FSD50k)
pierumikki let something through from, at most 10 seconds of each:

| Farts | Speech | Typing | Squeaks | Laughter | Coughs | Other sounds |
| --- | --- | --- | --- | --- | --- | --- |
| 86 of 97 | 5 of 90 | 2 of 59 | 4 of 60 | 3 of 38 | 1 of 29 | 7 of 120 |

The same farts, changed before pierumikki heard them:

| Change | Let through |
| --- | --- |
| Only the sound below 700 Hz, as a stand-in for a cushion over the microphone | 32 of 97 |
| A twentieth of the level | 73 of 97 |
| Speech mixed in, 6 dB quieter than the fart | 65 of 89 |

So the microphone belongs on the edge of the chair or under it, not inside the cushion. pierumikki
opens and closes the microphone and does not separate sounds, so talking over a fart is heard with
it, 1.4 seconds late.

## On a real chair microphone

A Hollyland LARK A1 on the chair has heard 18 seconds of speech and 58 seconds of a game and a call,
and nothing in them opened pierumikki. In its first real call it opened 0 times in 5.5 minutes and
then 17 times in 75 seconds, starting half a minute after a game was started on the same computer.
At least 5 of the 17 were no farts, and no fart has been tried yet.

That version ran the microphone on the clock of the sound card the call used. On PipeWire 1.6.12
this [restarts the microphone without end](https://gitlab.freedesktop.org/pipewire/pipewire/-/issues/5534),
here 94 times a second, and breaks up its sound. It happened on 12 of 12 starts of that version and
on none of 12 since the microphone keeps its own clock. Nobody counted the restarts during the first
call. In 11 minutes of a later one, 11 broken-up sounds scored as a fart and were skipped, the first
two of them before anyone had farted.

The table counts versions of 10 seconds of speech and chair sounds cut into pieces of 1 to 43 ms:

| What happened to the pieces | Let through |
| --- | --- |
| Some replaced by silence | 0 of 42, since pierumikki skips such sound |
| Every other one missing, or each played twice | 7 of 42 |

The model, `src/yamnet.onnx`, is Google's YAMNet, converted by
[audiomagic](https://huggingface.co/audiomagic/yamnet-onnx).
