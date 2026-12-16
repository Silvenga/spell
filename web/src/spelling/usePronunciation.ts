import { useCallback, useEffect, useRef, useState } from "react";

function englishVoice() {
  if (!window.speechSynthesis || typeof window.SpeechSynthesisUtterance !== "function") {
    return;
  }
  let dispatcherVoice: SpeechSynthesisVoice | undefined;
  for (const voice of window.speechSynthesis.getVoices()) {
    if (!/^en(?:-|$)/i.test(voice.lang)) {
      continue;
    }
    if (voice.localService === true) {
      return voice;
    }
    // Firefox marks named Linux Speech Dispatcher voices as remote (Mozilla bug 1840267).
    if (voice.voiceURI?.startsWith("urn:moz-tts:speechd:")) {
      dispatcherVoice ??= voice;
    }
  }
  return dispatcherVoice;
}

export function usePronunciation(text: string) {
  const [available, setAvailable] = useState(false);
  const [isSpeaking, setIsSpeaking] = useState(false);
  const active = useRef<SpeechSynthesisUtterance | null>(null);

  const stop = useCallback(() => {
    if (active.current) {
      active.current = null;
      setIsSpeaking(false);
      window.speechSynthesis.cancel();
    }
  }, []);

  useEffect(() => stop, [text, stop]);

  useEffect(() => {
    const synth = window.speechSynthesis;
    function refresh() {
      const voice = englishVoice();
      setAvailable(voice != null);
      if (!voice) {
        stop();
      }
    }
    synth?.addEventListener("voiceschanged", refresh);
    refresh();
    return () => synth?.removeEventListener("voiceschanged", refresh);
  }, [stop]);

  function pronounce() {
    stop();
    const voice = englishVoice();
    if (!voice) {
      setAvailable(false);
      return;
    }

    const utterance = new SpeechSynthesisUtterance(text);
    utterance.voice = voice;
    utterance.lang = voice.lang;
    function finish() {
      if (active.current === utterance) {
        active.current = null;
        setIsSpeaking(false);
      }
    }
    utterance.onend = finish;
    utterance.onerror = finish;
    active.current = utterance;
    setIsSpeaking(true);
    try {
      window.speechSynthesis.speak(utterance);
    } catch {
      finish();
    }
  }

  return { available, isSpeaking, pronounce };
}
