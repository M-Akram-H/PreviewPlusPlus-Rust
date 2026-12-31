// Hands over what the microphone hears. It runs where nothing else can hold it up.

registerProcessor("microphone", class extends AudioWorkletProcessor {
  process([input]) {
    // The browser uses the same memory again for what comes next.
    if (input[0]) this.port.postMessage(input[0].slice());
    return true;
  }
});
