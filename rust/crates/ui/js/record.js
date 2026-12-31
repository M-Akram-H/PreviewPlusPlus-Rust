// Listens to the microphone and packs what it hears as Opus, a format that needs little space.
// The server makes a file of it, see `recordings` there.

// Speech needs no more than this: a lecture of 90 minutes is about 45 MB.
const BITS_PER_SECOND = 64_000;
const PER_SECOND = 48_000;
// So much is lost at most if the app crashes.
const PIECE_SECONDS = 1;

const WHY = {
  NotAllowedError: "Allow Preview++ to use the microphone, in your system’s settings for privacy.",
  NotFoundError: "No microphone was found.",
  OverconstrainedError: "No microphone was found.",
  NotReadableError: "Another program uses the microphone.",
};

let running = null;

// `send` gets the packets of about a second, each with its size in front. `ended` is called if the microphone is gone.
// Throws a text that says why it does not work.
export async function start_recording(send, ended) {
  if (!navigator.mediaDevices?.getUserMedia) throw "A browser only allows that on this computer or with https.";
  if (!window.AudioEncoder) throw "This browser cannot record sound.";
  let stream, context;
  try {
    // What a browser does for calls would cut off words, and what is said at the far end of a room.
    const sound = { channelCount: 1, echoCancellation: false, noiseSuppression: false, autoGainControl: true };
    stream = await navigator.mediaDevices.getUserMedia({ audio: sound });
    context = new AudioContext({ sampleRate: PER_SECOND });
    await context.audioWorklet.addModule("/microphone.js");
    running = connect(stream, context, send);
    stream.getAudioTracks()[0].addEventListener("ended", ended);
    await context.resume();
  } catch (error) {
    stream?.getTracks().forEach((track) => track.stop());
    context?.close();
    running = null;
    throw WHY[error.name] ?? String(error.message ?? error);
  }
  stayAwake();
}

function connect(stream, context, send) {
  let packets = [], seconds = 0, samples = 0, problem = null;
  const hand_over = () => {
    if (!packets.length) return;
    const piece = new Uint8Array(packets.reduce((sum, packet) => sum + 2 + packet.length, 0));
    let at = 0;
    for (const packet of packets) {
      piece.set([packet.length & 255, packet.length >> 8], at);
      piece.set(packet, at + 2);
      at += 2 + packet.length;
    }
    [packets, seconds] = [[], 0];
    send(piece);
  };
  const encoder = new AudioEncoder({
    output(chunk) {
      const packet = new Uint8Array(chunk.byteLength);
      chunk.copyTo(packet);
      packets.push(packet);
      seconds += (chunk.duration || 20_000) / 1e6;
      if (seconds >= PIECE_SECONDS) hand_over();
    },
    error: (error) => (problem = error),
  });
  encoder.configure({ codec: "opus", sampleRate: context.sampleRate, numberOfChannels: 1, bitrate: BITS_PER_SECOND });
  const microphone = new AudioWorkletNode(context, "microphone", {
    numberOfOutputs: 0,
    channelCount: 1,
    channelCountMode: "explicit",
  });
  microphone.port.onmessage = ({ data }) => {
    if (problem) return;
    const timestamp = Math.round((samples / context.sampleRate) * 1e6);
    const sound = new AudioData({
      format: "f32-planar",
      sampleRate: context.sampleRate,
      numberOfFrames: data.length,
      numberOfChannels: 1,
      timestamp,
      data,
    });
    samples += data.length;
    encoder.encode(sound);
    sound.close();
  };
  const source = context.createMediaStreamSource(stream);
  source.connect(microphone);
  // The source belongs to the result, or the browser might clean it up.
  return { stream, context, source, encoder, hand_over, awake: null };
}

export async function pause_recording(is_paused) {
  await (is_paused ? running?.context.suspend() : running?.context.resume());
}

// All sound has been handed over when this is done.
export async function stop_recording() {
  if (!running) return;
  const { stream, context, encoder, hand_over, awake } = running;
  running = null;
  stream.getTracks().forEach((track) => track.stop());
  await context.close().catch(() => {});
  if (encoder.state === "configured") await encoder.flush().catch(() => {});
  hand_over();
  if (encoder.state !== "closed") encoder.close();
  await awake?.release().catch(() => {});
}

// A lecture is long, and nobody touches the computer meanwhile. The browser forgets this when the window is hidden.
async function stayAwake() {
  if (!running || document.visibilityState !== "visible" || (running.awake && !running.awake.released)) return;
  const awake = await navigator.wakeLock?.request("screen").catch(() => null);
  if (running) running.awake = awake;
  else awake?.release();
}

document.addEventListener("visibilitychange", stayAwake);
