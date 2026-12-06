import type { StudyData } from './data.js';

/** What the page reaches as `window.api` (see renderer/js/bridge.ts). */
export interface StudyApi {
  /** Read a markdown file (accepts ~, quotes and shell-escaped spaces). */
  readMd: (path: string) => Promise<string>;
  /**
   * Reads a picture named in a markdown file. `imagePath` is relative to the markdown file (or absolute / ~), and
   * the picture must be in that file's folder or below it. Rejects for anything else (wrong type, too large...).
   */
  readImage: (markdownPath: string, imagePath: string) => Promise<{ bytes: Uint8Array<ArrayBuffer>; mimeType: string }>;
  /** Downloads the text of a public https page (readings). Rejects with a message for anything else or on failure. */
  fetchText: (address: string) => Promise<{ text: string; url: string }>;
  /** Show a file picker; resolves to the chosen path or null if cancelled. */
  pickMd: () => Promise<string | null>;
  /** Show a save dialog and write `text` there; resolves to the chosen path, or null if cancelled. */
  saveMd: (fileName: string, text: string) => Promise<string | null>;
  /**
   * Everything saved in the database, or null if nothing has ever been saved to it.
   * Waits for the answer (it is not a promise), so the page can read its data while it starts up.
   */
  loadData: () => StudyData | null;
  /** Replaces what is saved with `data`. Waits until it is written; throws if it can't be. */
  saveData: (data: StudyData) => void;
}
