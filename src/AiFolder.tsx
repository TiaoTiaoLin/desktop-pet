import { Fragment, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Icon } from "./Icons";
import { Meter } from "./cake/ui";
import { FILES_NAME, usePlatform } from "./platform";

type AiFolder = { path: string; chosen: boolean; free_bytes: number | null };

const size = (n: number) =>
  n >= 1e12 ? `${(n / 1e12).toFixed(1)} TB` : n >= 1e9 ? `${(n / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(n / 1e6))} MB`;

/** A path that wraps only after a separator, never inside a folder's name. */
function Path({ path }: { path: string }) {
  const parts = path.split(/(?<=[\\/])/);
  return (
    <>
      {parts.map((p, i) => (
        <Fragment key={i}>
          {p}
          {i < parts.length - 1 && <wbr />}
        </Fragment>
      ))}
    </>
  );
}

/**
 * Where the AI files live, with room to choose another folder. Changing it
 * moves the files already downloaded. `need`: bytes about to be downloaded,
 * to warn when the drive is too full.
 */
export default function AiFolderRow({ need = 0, disabled = false, onMoved }: { need?: number; disabled?: boolean; onMoved?: () => void }) {
  const { os } = usePlatform();
  const [folder, setFolder] = useState<AiFolder | null>(null);
  // Picked, waiting for you to say "Move here" (null path: back to the default).
  const [ask, setAsk] = useState<AiFolder | { path: null; free_bytes: null } | null>(null);
  const [moving, setMoving] = useState<{ done: number; total: number } | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<AiFolder>("ai_folder_info").then(setFolder);
    const off = listen<{ done: number; total: number }>("ai-folder-progress", (e) => setMoving(e.payload));
    return () => {
      off.then((f) => f());
    };
  }, []);

  async function pick() {
    setError(null);
    try {
      const picked = await invoke<AiFolder | null>("ai_folder_pick");
      if (picked && picked.path !== folder?.path) setAsk(picked);
    } catch (e) {
      setError(String(e));
    }
  }

  async function move() {
    if (!ask) return;
    setError(null);
    setMoving({ done: 0, total: 0 });
    try {
      setFolder(await invoke<AiFolder>("ai_folder_set", { path: ask.path }));
      onMoved?.();
    } catch (e) {
      setError(String(e));
      invoke<AiFolder>("ai_folder_info").then(setFolder);
    } finally {
      setMoving(null);
      setAsk(null);
    }
  }

  if (!folder) return null;
  const short = folder.free_bytes != null && need > 0 && folder.free_bytes < need;
  const pct = moving && moving.total ? (moving.done / moving.total) * 100 : 0;
  return (
    <section className="ai-folder">
      <div className="ai-folder-head">
        <Icon name="folder" />
        <div>
          <span className="choice-label">Where AI files are kept</span>
          <span className="meta">Chat, voice and the dictionary. A few GB, so any drive with room is fine.</span>
        </div>
      </div>

      <button className="ai-folder-path" title={`Open in ${FILES_NAME[os]}`} onClick={() => invoke("ai_folder_open").catch((e) => setError(String(e)))}>
        <span>
          <Path path={folder.path} />
        </span>
        <span className="open" aria-hidden>
          ↗
        </span>
      </button>

      {moving ? (
        <div className="ai-folder-foot moving">
          <Meter seed="moving" label="Moving files" value={pct / 100} />
          <span className="meta">
            Moving{moving.total > 0 ? ` ${size(moving.done)} of ${size(moving.total)}` : "…"} · chat and voice wake up again
            when it's done
          </span>
        </div>
      ) : ask ? (
        <div className="ai-folder-foot ask">
          <span className="ask-text">
            Move to {ask.path ? <strong><Path path={ask.path} /></strong> : <strong>Mochi's own folder</strong>}?
            {ask.free_bytes != null && ` ${size(ask.free_bytes)} free there.`} Files already downloaded come along.
          </span>
          <span className="storage-buttons">
            <button className="primary" onClick={move}>
              Move here
            </button>
            <button onClick={() => setAsk(null)}>Cancel</button>
          </span>
        </div>
      ) : (
        <div className="ai-folder-foot">
          <span className="storage-buttons">
            <button disabled={disabled} onClick={pick}>
              Change folder…
            </button>
            {folder.chosen && (
              <button disabled={disabled} onClick={() => setAsk({ path: null, free_bytes: null })} title="Back to Mochi's own folder">
                Use default
              </button>
            )}
          </span>
          {folder.free_bytes != null && (
            <span className={short ? "meta free short" : "meta free"}>
              {short ? `Only ${size(folder.free_bytes)} free; needs ${size(need)}` : `${size(folder.free_bytes)} free`}
            </span>
          )}
        </div>
      )}
      {error && <p className="error">{error}</p>}
    </section>
  );
}
