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
it, 1.3 seconds late.

The model, `src/yamnet.onnx`, is Google's YAMNet, converted by
[audiomagic](https://huggingface.co/audiomagic/yamnet-onnx).
