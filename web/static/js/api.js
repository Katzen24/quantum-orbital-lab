const query = (values) => new URLSearchParams(values).toString();

async function request(path, values, signal) {
  const response = await fetch(values ? `${path}?${query(values)}` : path, { signal });
  if (!response.ok) {
    const problem = await response.json().catch(() => ({}));
    throw new Error(problem.error || `The server answered ${response.status}`);
  }
  return response;
}

export async function getJson(path, values, signal) {
  return (await request(path, values, signal)).json();
}

export async function getBuffers(path, values, signal) {
  const data = await (await request(path, values, signal)).arrayBuffer();
  const size = new DataView(data).getUint32(0, true);
  const meta = JSON.parse(new TextDecoder().decode(new Uint8Array(data, 4, size)));
  const arrays = {};
  let offset = 4 + size;
  for (const [name, type, length] of meta.layout) {
    arrays[name] = type === "u32" ? new Uint32Array(data, offset, length) : new Float32Array(data, offset, length);
    offset += 4 * length;
  }
  return { meta, arrays };
}

export function latestOnly() {
  let controller = null;
  return async (work) => {
    controller?.abort();
    const mine = new AbortController();
    controller = mine;
    try {
      const result = await work(mine.signal);
      return mine.signal.aborted ? null : result;
    } catch (error) {
      if (mine.signal.aborted) return null;
      throw error;
    }
  };
}
