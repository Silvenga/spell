import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { usePronunciation } from "./usePronunciation";

const local = { lang: "en-US", localService: true };
const remote = { lang: "en-US", localService: false, voiceURI: "https://example.com/voice" };
const dispatcher = {
  lang: "en-GB",
  localService: false,
  voiceURI: "urn:moz-tts:speechd:English?en-GB",
};
const synth = Object.assign(new EventTarget(), {
  getVoices: vi.fn<() => (typeof local)[]>(),
  speak: vi.fn<(utterance: { onend: () => void; onerror: () => void }) => void>(),
  cancel: vi.fn<SpeechSynthesis["cancel"]>(),
});

beforeEach(() => {
  synth.getVoices.mockReturnValue([local]);
  vi.stubGlobal("speechSynthesis", synth);
  vi.stubGlobal(
    "SpeechSynthesisUtterance",
    class {
      constructor(public text: string) {}
    },
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.resetAllMocks();
});

test("When voices change then a local English voice should take priority over Speech Dispatcher", () => {
  synth.getVoices.mockReturnValue([remote, { lang: "fr", localService: true }]);
  const { result } = renderHook(() => usePronunciation("time of flight"));
  expect(result.current.available).toBe(false);

  synth.getVoices.mockReturnValue([remote, dispatcher, local]);
  act(() => synth.dispatchEvent(new Event("voiceschanged")));
  expect(result.current.available).toBe(true);
  act(() => result.current.pronounce());

  expect(synth.speak).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ text: "time of flight", voice: local }),
  );
  synth.getVoices.mockReturnValue([remote]);
  act(() => result.current.pronounce());
  expect(result.current.available).toBe(false);
  expect(synth.speak).toHaveBeenCalledOnce();
});

test("When Firefox marks Speech Dispatcher as remote then playback should use the system voice", () => {
  synth.getVoices.mockReturnValue([remote, dispatcher]);
  const { result } = renderHook(() => usePronunciation("time of flight"));

  act(() => result.current.pronounce());

  expect(result.current.available).toBe(true);
  expect(synth.speak).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ voice: dispatcher }),
  );
});

test("When playback is interrupted then only the latest utterance should control feedback", () => {
  const { result } = renderHook(() => usePronunciation("time of flight"));
  act(() => result.current.pronounce());

  act(() => result.current.pronounce());
  act(() => synth.speak.mock.calls[0]![0].onend());

  expect(synth.cancel).toHaveBeenCalledOnce();
  expect(result.current.isSpeaking).toBe(true);
  act(() => synth.speak.mock.calls[1]![0].onerror());
  expect(result.current.isSpeaking).toBe(false);
});
