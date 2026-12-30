# What gets through

How many clips of the evaluation set of [FSD50K](https://huggingface.co/datasets/Fhrozen/FSD50k)
pierumikki let something through from, at most 10 seconds of each:

| Version | Farts | Speech | Typing | Squeaks | Laughter | Coughs | Other sounds |
| --- | --- | --- | --- | --- | --- | --- | --- |
| This one | 77 of 97 | 1 of 87 | 1 of 60 | 3 of 59 | 2 of 40 | 0 of 30 | 4 of 120 |
| Before it listened for coughs | 79 of 97 | 1 of 87 | 1 of 60 | 3 of 59 | 2 of 40 | 1 of 30 | 4 of 120 |
| Before it ignored quiet sounds | 80 of 97 | 5 of 87 | 2 of 60 | 4 of 59 | 3 of 40 | 1 of 30 | 7 of 120 |

Six more farts are skipped because their recordings hold stretches of exact silence, which
pierumikki takes for a broken radio link. With a faint noise in place of that silence, the version
before it listened for coughs let 85 of 97 through.

Sound quieter than -40 dBFS over 0.96 seconds is ignored, so these figures rest on how loud the
recordings are.

A fart is let through until it dies away, or for 2 seconds after the last part that scores as one.
Before, only the parts that scored were. That gave 22 of the 80 farts a longer sound, and those cut
to less than nine tenths of their energy went from 21 to 16.

The same farts, changed before pierumikki heard them:

| Change | This version | Before it ignored quiet sounds |
| --- | --- | --- |
| Only the sound below 700 Hz, as a stand-in for a cushion over the microphone | 28 of 97 | 30 of 97 |
| A twentieth of the level | 15 of 97 | 67 of 97 |
| Speech mixed in, 6 dB quieter than the fart | 65 of 90 | 67 of 90 |

So the microphone belongs on the edge of the chair or under it, not inside the cushion. pierumikki
opens and closes the microphone and does not separate sounds, so talking over a fart is heard with
it, 1.4 seconds late.

## On a real chair microphone

A Hollyland LARK A1 on the chair has heard 18 seconds of speech and 58 seconds of a game and a call,
and nothing in them opened pierumikki. In its first real call it opened 0 times in 5.5 minutes and
then 17 times in 75 seconds, starting half a minute after a game was started on the same computer.
At least 5 of the 17 were no farts.

That version ran the microphone on the clock of the sound card the call used. On PipeWire 1.6.12
this [restarts the microphone without end](https://gitlab.freedesktop.org/pipewire/pipewire/-/issues/5534),
here 94 times a second, and breaks up its sound. It happened on 12 of 12 starts of that version and
on none of 12 since the microphone keeps its own clock. Nobody counted the restarts during the first
call. In 11 minutes of a later one, 11 broken-up sounds scored as a fart and were skipped, the first
two of them before anyone had farted.

Two farts were tried the same day, and both were recognised, at -26 dBFS. The second was cut to 0.15
seconds, which is why a fart is now followed until it dies away. That has not been tried on a real
one yet. In 2.3 hours of the same evening, 22 sounds that nobody reported as a fart scored as one.
Nineteen of them were logged at -41 dBFS or quieter, where this version ignores them, and three at
-23, -28 and -36.

Ten such sounds were then recorded, the last two of those 22 among them, and the person on the chair
said what each one was. Two were farts they had not reported, five were coughs, one of them with the
chair creaking, one was the chair creaking, one probably a mouse click and one unknown. This is how
often each kind got through when every recording was started at 12 points 20 ms apart:

| Sound | -40 dBFS, before it listened for coughs | -40 dBFS, this version | -45 dBFS, this version |
| --- | --- | --- | --- |
| 2 farts | 0 of 24 | 0 of 24 | 18 of 24 |
| 5 coughs | 11 of 60 | 4 of 60 | 11 of 60 |
| 3 others | 0 of 36 | 0 of 36 | 3 of 36 |

The score at which a cough counts was picked on these same five coughs, so new ones may do worse.

The next table was measured before pierumikki ignored quiet sounds. It counts versions of 10 seconds
of speech and chair sounds cut into pieces of 1 to 43 ms:

| What happened to the pieces | Let through |
| --- | --- |
| Some replaced by silence | 0 of 42, since pierumikki skips such sound |
| Every other one missing, or each played twice | 7 of 42 |

The model, `src/yamnet.onnx`, is Google's YAMNet, converted by
[audiomagic](https://huggingface.co/audiomagic/yamnet-onnx).
