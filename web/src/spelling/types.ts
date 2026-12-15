export type Edit = {
  input: string;
  precedingText: string;
  originalWord: string;
};

export type Suggestion = {
  text: string;
  word: string;
  selectionStart: number;
  selectionEnd: number;
};
