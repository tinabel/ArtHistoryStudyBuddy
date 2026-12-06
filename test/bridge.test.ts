/**
 * @jest-environment jsdom
 */
// The page's side of the link to the Rust backend, with the backend replaced by a stand-in.
import { createApi } from '../src/renderer/js/bridge.js';

describe('createApi', () => {
  it('passes arguments to the backend and turns picture bytes into a byte array', async () => {
    const invoke = jest.fn().mockResolvedValue({ bytes: [1, 2, 3], mimeType: 'image/png' });
    const picture = await createApi(invoke).readImage('/notes/exam.md', 'a.png');
    expect(invoke).toHaveBeenCalledWith('read_image', { markdownPath: '/notes/exam.md', imagePath: 'a.png' });
    expect(picture).toEqual({ bytes: new Uint8Array([1, 2, 3]), mimeType: 'image/png' });
  });

  it("turns the backend's plain-text failure into an Error with that message", async () => {
    const api = createApi(jest.fn().mockRejectedValue('That address is not on the public internet.'));
    await expect(api.fetchText('https://10.0.0.1/')).rejects.toThrow('That address is not on the public internet.');
  });

  it('loads and saves synchronously, throwing what the backend says when it fails', () => {
    const sent: unknown[] = [];
    const answers = [{ status: 200, responseText: 'null' }, { status: 500, responseText: 'disk is full' }];
    jest.spyOn(window, 'XMLHttpRequest').mockImplementation(() => {
      const request = {
        status: 0,
        responseText: '',
        open: (method: string, address: string, isAsync: boolean) => { sent.push(method, address, isAsync); },
        send: () => { Object.assign(request, answers.shift()); },
      };
      return request as unknown as XMLHttpRequest;
    });
    const api = createApi(jest.fn());
    expect(api.loadData()).toBeNull();
    expect(() => { api.saveData({ courses: [], exams: [] }); }).toThrow('disk is full');
    expect(sent).toEqual(['GET', 'study://localhost/data', false, 'POST', 'study://localhost/data', false]);
  });
});
