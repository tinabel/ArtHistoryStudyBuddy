// Connects `window.api` (see shared/api.d.ts) to the Tauri backend in src-tauri. Imported first by app.ts, so the
// api exists before anything reads it. Outside Tauri (the tests) it does nothing and leaves their stand-in in place.
import type { StudyApi } from '../../shared/api.js';
import type { StudyData } from '../../shared/data.js';

type Invoke = (command: string, args?: Record<string, unknown>) => Promise<unknown>;

const DATA_ADDRESS = 'study://localhost/data';

/** A command's failure arrives as plain text: make it an Error, which is what the rest of the page expects. */
async function call<T>(invoke: Invoke, command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke(command, args) as T;
  } catch (error) {
    throw new Error(String(error), { cause: error });
  }
}

/** A synchronous request for the saved data (see `answer_data` in main.rs): returns the answer or throws its error. */
function requestData(method: 'GET' | 'POST', body?: string): string {
  const request = new XMLHttpRequest();
  request.open(method, DATA_ADDRESS, false);
  request.send(body);
  if (request.status !== 200) throw new Error(request.responseText || 'Could not reach the database.');
  return request.responseText;
}

export function createApi(invoke: Invoke): StudyApi {
  return {
    readMd: (path) => call(invoke, 'read_md', { path }),
    readImage: async (markdownPath, imagePath) => {
      const picture = await call<{ bytes: number[]; mimeType: string }>(invoke, 'read_image', { markdownPath, imagePath });
      return { bytes: new Uint8Array(picture.bytes), mimeType: picture.mimeType };
    },
    fetchText: (address) => call(invoke, 'fetch_text', { address }),
    pickMd: () => call(invoke, 'pick_md'),
    saveMd: (fileName, text) => call(invoke, 'save_md', { fileName, text }),
    loadData: () => JSON.parse(requestData('GET')) as StudyData | null,
    saveData: (data) => { requestData('POST', JSON.stringify(data)); },
  };
}

const tauri = (window as { __TAURI__?: { core: { invoke: Invoke } } }).__TAURI__;
if (tauri) {
  const { invoke } = tauri.core;
  window.api = createApi(invoke);
  // Links (source citations) open in the default browser, never in the app's window.
  document.addEventListener('click', (event) => {
    const link = event.target instanceof Element ? event.target.closest<HTMLAnchorElement>('a[href]') : null;
    if (!link) return;
    event.preventDefault();
    void invoke('open_link', { url: link.href });
  });
}
