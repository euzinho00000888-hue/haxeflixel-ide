// Ponte com o núcleo Rust: Tauri (app) ou HTTP (servidor de desenvolvimento no navegador).
const T = window.__TAURI__;

export async function api(cmd, args = {}) {
  if (T && T.core) {
    try {
      return await T.core.invoke('call', { cmd, args });
    } catch (e) {
      throw new Error(typeof e === 'string' ? e : (e && e.message) || String(e));
    }
  }
  const r = await fetch('/api/' + cmd, { method: 'POST', body: JSON.stringify(args) });
  const j = await r.json();
  if (j.error) throw new Error(j.error);
  return j.ok;
}
