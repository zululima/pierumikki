// SPDX-License-Identifier: AGPL-3.0-or-later
use pierumikki::detector::{Detector, Tuning};
use pierumikki::gate::{Gate, RATE};
use pierumikki::memory::Memory;
use pipewire as pw;
use pw::loop_::Signal;
use pw::properties::{PropertiesBox, properties};
use pw::spa::{self, pod::Pod, utils::Direction};
use pw::stream::{StreamFlags, StreamListener, StreamRc, StreamState};
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const HELP: &str = "\
Usage: pierumikki [--mic <text>] [--into <node name>] [--while <node name>] [--silent]
                  [--keep <folder>]

Listens to a chair microphone and plays only the farts, 1.4 s late, into a PipeWire node.

  --mic <text>   the microphone whose node name or description holds this text; without it,
                 the first USB microphone that looks wireless, such as a Hollyland LARK A1
  --into <name>  where the farts go, call_mix by default
  --while <name> a source that turns the microphone on while something records it, call_mic
                 (\"Call mic\") by default; give it again for each further source
  --silent       play nothing and only log what would have been let through
  --keep <folder> hold the microphone's last 2 minutes in memory, and write them to this folder
                 with their scores at each SIGUSR1, never otherwise";

/// The LARK A1's receiver calls itself a Microphone, as the ALSA card name shows.
const LIKELY_MICS: [&str; 6] = [
    "microphone",
    "wireless mic",
    "hollyland",
    "lark",
    "dji",
    "rode",
];

struct Options {
    mic: Option<String>,
    into: String,
    during: Vec<String>,
    silent: bool,
    keep: Option<String>,
}

impl Options {
    fn read() -> Result<Self, String> {
        let mut options = Options {
            mic: None,
            into: "call_mix".into(),
            during: Vec::new(),
            silent: false,
            keep: None,
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or(format!("{arg} needs a value"));
            match arg.as_str() {
                "--mic" => options.mic = Some(plain(&value()?)),
                "--into" => options.into = value()?,
                "--while" => options.during.push(value()?),
                "--silent" => options.silent = true,
                "--keep" => options.keep = Some(value()?),
                "-h" | "--help" => {
                    println!("{HELP}");
                    std::process::exit(0);
                }
                _ => return Err(format!("unknown option {arg}")),
            }
        }
        if options.during.is_empty() {
            options.during.push("call_mic".into());
        }
        Ok(options)
    }

    fn is_the_mic(&self, name: &str, description: &str) -> bool {
        let text = plain(&format!("{name} {description}"));
        match &self.mic {
            Some(mic) => text.contains(mic.as_str()),
            None => {
                name.starts_with("alsa_input.usb-") && LIKELY_MICS.iter().any(|m| text.contains(m))
            }
        }
    }
}

fn plain(text: &str) -> String {
    text.to_lowercase().replace('_', " ")
}

/// What the registry shows of the microphone and of who records the sources.
#[derive(Default)]
struct Graph {
    mic: Option<(u32, String)>,
    sources: HashSet<u32>,
    /// Each link's id, with the node it takes sound from.
    links: HashMap<u32, u32>,
    streams: Option<Streams>,
}

impl Graph {
    /// Opens the microphone when a source is first recorded and closes it when none is any more.
    fn update(&mut self, core: &pw::core::CoreRc, gate: &Rc<RefCell<Gate>>, options: &Options) {
        let in_use = self.links.values().any(|from| self.sources.contains(from));
        match (&self.mic, &self.streams) {
            (Some((_, name)), None) if in_use => match connect(core, gate, name, options) {
                Ok(streams) => {
                    println!("microphone on");
                    self.streams = Some(streams);
                }
                Err(e) => eprintln!("could not connect to {name}: {e}"),
            },
            (mic, Some(_)) if mic.is_none() || !in_use => {
                println!("microphone off");
                self.streams = None;
                // So nothing it heard stays in memory.
                gate.borrow_mut().restart();
            }
            _ => {}
        }
    }
}

/// Both ends of the gate. Dropping them lets go of the microphone.
struct Streams {
    _listeners: [StreamListener<()>; 2],
    _streams: [StreamRc; 2],
}

fn main() {
    let options = Options::read().unwrap_or_else(|e| {
        eprintln!("{e}\n\n{HELP}");
        std::process::exit(2);
    });
    if let Err(e) = run(options) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run(options: Options) -> Result<(), Box<dyn std::error::Error>> {
    pw::init();
    let main_loop = pw::main_loop::MainLoopRc::new(None)?;
    // This blocks the signal in the one thread there is, and each later thread inherits that. A
    // thread that did not block it would end the program.
    let to_save: Rc<OnceCell<Rc<RefCell<Gate>>>> = Rc::default();
    let _signal = main_loop.loop_().add_signal_local(Signal::USR1, {
        let to_save = to_save.clone();
        move || {
            if let Some(gate) = to_save.get() {
                gate.borrow().save();
            }
        }
    });

    let detector = Detector::new(Tuning::default())?;
    let memory = options
        .keep
        .as_ref()
        .map(|folder| Memory::new(folder.into()));
    let gate = Rc::new(RefCell::new(Gate::new(detector, memory)));
    let _ = to_save.set(gate.clone());

    let context = pw::context::ContextRc::new(&main_loop, None)?;
    let core = context.connect_rc(None)?;
    let registry = core.get_registry_rc()?;

    let failed = Rc::new(RefCell::new(None));
    let _core_listener = core
        .add_listener_local()
        .error({
            let (main_loop, failed) = (main_loop.clone(), failed.clone());
            move |id, _seq, _res, message| {
                if id == pw::core::PW_ID_CORE {
                    *failed.borrow_mut() = Some(message.to_string());
                    main_loop.quit();
                }
            }
        })
        .register();

    let graph: Rc<RefCell<Graph>> = Rc::default();
    let options = Rc::new(options);
    let _registry_listener = registry
        .add_listener_local()
        .global({
            let (graph, core, gate, options) =
                (graph.clone(), core.clone(), gate.clone(), options.clone());
            move |global| {
                let Some(props) = global.props else { return };
                let get = |key| props.get(key).unwrap_or_default();
                let mut graph = graph.borrow_mut();
                if let Ok(from) = get("link.output.node").parse() {
                    graph.links.insert(global.id, from);
                } else if get("media.class") != "Audio/Source" {
                    return;
                } else if options.during.iter().any(|name| name == get("node.name")) {
                    graph.sources.insert(global.id);
                } else if graph.mic.is_none()
                    && options.is_the_mic(get("node.name"), get("node.description"))
                {
                    println!(
                        "chair microphone: {} ({})",
                        get("node.description"),
                        get("node.name")
                    );
                    graph.mic = Some((global.id, get("node.name").to_string()));
                } else {
                    return;
                }
                graph.update(&core, &gate, &options);
            }
        })
        .global_remove(move |id| {
            let mut graph = graph.borrow_mut();
            graph.links.remove(&id);
            graph.sources.remove(&id);
            if graph.mic.as_ref().is_some_and(|(mic, _)| *mic == id) {
                println!("chair microphone unplugged");
                graph.mic = None;
            }
            graph.update(&core, &gate, &options);
        })
        .register();

    main_loop.run();
    match failed.take() {
        Some(message) => Err(message.into()),
        None => Ok(()),
    }
}

fn connect(
    core: &pw::core::CoreRc,
    gate: &Rc<RefCell<Gate>>,
    from: &str,
    options: &Options,
) -> Result<Streams, pw::Error> {
    let input = StreamRc::new(
        core.clone(),
        "pierumikki.in",
        stream_props("pierumikki_in", "Capture", from),
    )?;
    let output = StreamRc::new(
        core.clone(),
        "pierumikki",
        stream_props("pierumikki", "Playback", &options.into),
    )?;

    let hearing = input
        .add_local_listener::<()>()
        .state_changed({
            let gate = gate.clone();
            move |_, _, _, new| {
                if new == StreamState::Streaming {
                    gate.borrow_mut().restart();
                }
            }
        })
        .process({
            let gate = gate.clone();
            move |stream, _| {
                while let Some(mut buffer) = stream.dequeue_buffer() {
                    let Some(data) = buffer.datas_mut().first_mut() else {
                        continue;
                    };
                    let (from, size) =
                        (data.chunk().offset() as usize, data.chunk().size() as usize);
                    let Some(bytes) = data.data().and_then(|d| d.get(from..from + size)) else {
                        continue;
                    };
                    let samples = bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|b| f32::from_le_bytes(*b));
                    gate.borrow_mut().hear(samples.collect());
                }
            }
        })
        .register()?;

    let playing = output
        .add_local_listener::<()>()
        .process({
            let gate = gate.clone();
            let (mut was_open, silent) = (false, options.silent);
            move |stream, _| {
                let Some(mut buffer) = stream.dequeue_buffer() else {
                    return;
                };
                let wanted = buffer.requested() as usize;
                let Some(data) = buffer.datas_mut().first_mut() else {
                    return;
                };
                let Some(bytes) = data.data() else { return };
                let room = bytes.len() / 4;
                let mut samples = vec![0.0; if wanted == 0 { room } else { wanted.min(room) }];
                let mut gate = gate.borrow_mut();
                gate.play(&mut samples);
                if gate.is_open() != was_open {
                    was_open = !was_open;
                    println!("{}", if was_open { "fart: open" } else { "closed" });
                }
                if silent {
                    samples.fill(0.0);
                }
                for (b, s) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(&samples) {
                    *b = s.to_le_bytes();
                }
                let chunk = data.chunk_mut();
                *chunk.offset_mut() = 0;
                *chunk.stride_mut() = 4;
                *chunk.size_mut() = samples.len() as u32 * 4;
            }
        })
        .register()?;

    let format = mono_format();
    let flags = StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS;
    let format = || Pod::from_bytes(&format).expect("a valid format");
    input.connect(Direction::Input, None, flags, &mut [format()])?;
    output.connect(Direction::Output, None, flags, &mut [format()])?;
    Ok(Streams {
        _listeners: [hearing, playing],
        _streams: [input, output],
    })
}

fn stream_props(name: &str, category: &str, target: &str) -> PropertiesBox {
    properties! {
        "node.name" => name,
        "media.type" => "Audio",
        "media.category" => category,
        "media.name" => "Farts from the chair",
        "node.description" => "Farts from the chair",
        // No group for the two ends: PipeWire 1.6 can restart a microphone every few milliseconds
        // when it follows another sound card's clock, so this one keeps its own.
        // https://gitlab.freedesktop.org/pipewire/pipewire/-/issues/5534
        "node.latency" => "1024/48000",
        "target.object" => target,
        // Never the speakers or another microphone when the target is missing.
        "node.dont-fallback" => "true",
        "node.linger" => "true",
        // Easy Effects moves streams that lack this.
        "node.dont-move" => "true",
    }
}

fn mono_format() -> Vec<u8> {
    let mut info = spa::param::audio::AudioInfoRaw::new();
    info.set_format(spa::param::audio::AudioFormat::F32LE);
    info.set_rate(RATE as u32);
    info.set_channels(1);
    let mut position = [0; spa::param::audio::MAX_CHANNELS];
    position[0] = spa::sys::SPA_AUDIO_CHANNEL_MONO;
    info.set_position(position);
    let object = spa::pod::Object {
        type_: spa::sys::SPA_TYPE_OBJECT_Format,
        id: spa::sys::SPA_PARAM_EnumFormat,
        properties: info.into(),
    };
    let out = std::io::Cursor::new(Vec::new());
    spa::pod::serialize::PodSerializer::serialize(out, &spa::pod::Value::Object(object))
        .expect("a format always fits in memory")
        .0
        .into_inner()
}
