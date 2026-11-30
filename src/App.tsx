import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./App.css";

type DriveFile = {
  id: string;
  name: string;
  mimeType: string;
  size?: string;
  md5Checksum?: string;
  modifiedTime?: string;
  thumbnailLink?: string;
  ownedByMe?: boolean;
};
type DriveGroup = { md5: string; size: number; files: DriveFile[] };
type DriveScan = {
  totalFiles: number;
  totalBytes: number;
  groups: DriveGroup[];
  reclaimableBytes: number;
  nativeDocs: number;
  biggest: DriveFile[];
};
type IndexStats = { files: number; newly_hashed: number; duplicate_files: number; duplicate_bytes: number };
type Compare = {
  inLocalCount: number; inLocalBytes: number; missingCount: number; missingBytes: number; noHashCount: number;
  inLocal: { file: DriveFile; localPath: string }[];
  missing: DriveFile[];
};
type Progress = { done: number; total: number; skipped: number; errors: number; bytesDone: number; bytesTotal: number; current: string; finished: boolean; unsupported: number };
type ArchiveResult = { status: "guardado" | "ya_existia"; path: string };

const ROOT = "D:\\Biblioteca";
const EXTRA = ["D:\\Fotos"];

const fmt = (b: number) =>
  b > 1e9 ? `${(b / 1e9).toFixed(2)} GB` : b > 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.round(b / 1e3)} KB`;

function Thumb({ f }: { f: DriveFile }) {
  const [src, setSrc] = useState<string>();
  useEffect(() => {
    if (!f.thumbnailLink) return;
    invoke<string>("drive_thumbnail", { url: f.thumbnailLink }).then(setSrc).catch(() => {});
  }, [f.thumbnailLink]);
  return src ? <img src={src} alt={f.name} /> : <div className="ph">{f.mimeType.split("/")[1]?.slice(0, 6)}</div>;
}

function App() {
  const [logged, setLogged] = useState(false);
  const [scan, setScan] = useState<DriveScan>();
  const [stats, setStats] = useState<IndexStats>();
  const [log, setLog] = useState<string[]>([]);
  const [busy, setBusy] = useState<string>();
  const [done, setDone] = useState<Record<string, string>>({});
  const [prog, setProg] = useState<Progress>();
  const [cmp, setCmp] = useState<Compare>();
  const [confirmTrash, setConfirmTrash] = useState(false);
  const [tab, setTab] = useState<"dups" | "big" | "local" | "missing">("dups");

  const say = (m: string) => setLog((l) => [m, ...l].slice(0, 30));
  const run = async (label: string, fn: () => Promise<void>) => {
    setBusy(label);
    try {
      await fn();
    } catch (e) {
      say(`Error: ${e}`);
    }
    setBusy(undefined);
  };

  useEffect(() => {
    invoke<boolean>("drive_status").then(setLogged);
    const un = listen<Progress>("backup-progress", (e) => setProg(e.payload));
    invoke("library_init", { root: ROOT }).catch((e) => say(`Error: ${e}`));
    return () => { un.then((f) => f()); };
  }, []);

  const login = () =>
    run("Esperando inicio de sesión en el navegador…", async () => {
      await invoke("drive_login");
      setLogged(true);
      say("Drive conectado");
    });
  const doIndex = () =>
    run("Indexando biblioteca y D:\\Fotos…", async () => {
      const s = await invoke<IndexStats>("library_index", { extraRoots: EXTRA });
      setStats(s);
      say(`Índice: ${s.files} archivos, ${s.duplicate_files} repetidos (${fmt(s.duplicate_bytes)})`);
    });
  const doScan = () =>
    run("Escaneando Drive…", async () => {
      setScan(await invoke<DriveScan>("drive_scan"));
    });

  const backupAll = () =>
    run("Respaldando Drive en la biblioteca…", async () => {
      const r = await invoke<Progress>("drive_backup_all");
      say(`Respaldo terminado: ${r.done} guardados, ${r.skipped} ya existían, ${r.errors} errores${r.errors ? ` (ver ${ROOT}\\_Registro\\backup_errors.txt)` : ""}`);
    });

  const exportDocs = () =>
    run("Respaldando documentos de Google…", async () => {
      const r = await invoke<Progress>("drive_export_docs");
      say(`Docs de Google: ${r.done} exportados, ${r.skipped} ya estaban al día, ${r.unsupported} de tipos no exportables (formularios, sitios…), ${r.errors} errores${r.errors ? ` (ver ${ROOT}\\_Registro\\export_errors.txt)` : ""}`);
    });

  const trashBackedUp = () =>
    run("Respaldando: quitando de Drive lo ya guardado…", async () => {
      setConfirmTrash(false);
      const r = await invoke<Progress>("drive_trash_backed_up");
      setCmp(undefined);
      say(`Enviados a la papelera de Drive: ${r.done} (${fmt(r.bytesDone)}) · ${r.skipped} siguen solo en Drive · ${r.errors} errores${r.errors ? ` (ver ${ROOT}\\_Registro\\trash_errors.txt)` : ""}. Registro: ${ROOT}\\_Registro\\trash_log.txt`);
    });

  const doCompare = () =>
    run("Comparando Drive con el PC…", async () => {
      const c = await invoke<Compare>("drive_vs_local");
      setCmp(c);
      setTab("local");
      say(`Ya en el PC: ${c.inLocalCount} (${fmt(c.inLocalBytes)}) · Solo en Drive: ${c.missingCount} (${fmt(c.missingBytes)})`);
    });

  const archive = (f: DriveFile, trash: boolean) =>
    run(`${f.name}…`, async () => {
      const r = await invoke<ArchiveResult>("drive_archive", {
        id: f.id,
        md5: f.md5Checksum,
        size: Number(f.size ?? 0),
        name: f.name,
        trashAfter: trash,
      });
      setDone((d) => ({ ...d, [f.id]: r.status === "ya_existia" ? "Ya existía localmente" : "Guardado" }));
      say(`${f.name}: ${r.status} → ${r.path}${trash ? " (original en papelera)" : ""}`);
    });
  const trashOnly = (f: DriveFile) =>
    run(`${f.name}…`, async () => {
      await invoke("drive_trash", { id: f.id });
      setDone((d) => ({ ...d, [f.id]: "En papelera" }));
    });

  // Papelera directa (sin copia local) solo para copias repetidas dentro de Drive: siempre queda
  // otra copia. Para todo lo demás, "Guardar y quitar de Drive" comprueba antes la copia en el PC.
  // Los archivos compartidos por otra persona no se pueden mandar a la papelera.
  const Card = ({ f, dupOf }: { f: DriveFile; dupOf?: DriveFile }) => {
    const mine = f.ownedByMe !== false;
    return (
      <div className="card">
        <Thumb f={f} />
        <div className="name" title={f.name}>{f.name}</div>
        <div className="meta">{fmt(Number(f.size ?? 0))} · {f.modifiedTime?.slice(0, 10)}{mine ? "" : " · compartido contigo"}</div>
        {done[f.id] ? (
          <div className="ok">{done[f.id]}</div>
        ) : (
          <div className="actions">
            {f.md5Checksum && (
              <button disabled={!!busy} onClick={() => archive(f, false)}>Guardar</button>
            )}
            {f.md5Checksum && mine && (
              <button disabled={!!busy} onClick={() => archive(f, true)}>Guardar y quitar de Drive</button>
            )}
            {dupOf && mine && (
              <button className="danger" disabled={!!busy} onClick={() => trashOnly(f)}>Papelera (repetido)</button>
            )}
          </div>
        )}
      </div>
    );
  };

  return (
    <main>
      <h1>iclean</h1>
      <p className="sub">Biblioteca: {ROOT} · nada se borra de forma definitiva (papelera de Drive, recuperable 30 días)</p>
      <div className="bar">
        <button onClick={login} disabled={!!busy || logged}>{logged ? "Drive conectado ✓" : "1. Conectar Drive"}</button>
        <button onClick={doIndex} disabled={!!busy}>2. Indexar biblioteca + D:\Fotos</button>
        <button onClick={doScan} disabled={!!busy || !logged}>3. Escanear Drive</button>
        <button onClick={doCompare} disabled={!!busy || !logged}>4. Comparar Drive vs PC</button>
        <button onClick={backupAll} disabled={!!busy || !logged}>5. Respaldar todo Drive</button>
        <button onClick={exportDocs} disabled={!!busy || !logged}>6. Exportar docs de Google</button>
        <button className="danger" onClick={() => setConfirmTrash(true)} disabled={!!busy || !logged || !cmp || !cmp.inLocalCount}
          title={cmp ? "" : "Primero ejecuta el paso 4 (Comparar Drive vs PC)"}>7. Quitar de Drive lo ya guardado</button>
        {busy?.startsWith("Respaldando") && <button className="danger" onClick={() => invoke("drive_backup_cancel")}>Cancelar</button>}
      </div>
      {confirmTrash && cmp && !busy && (
        <div className="summary">
          Se enviarán a la papelera de Drive hasta {cmp.inLocalCount} archivos ({fmt(cmp.inLocalBytes)}) que ya están en el PC.
          Antes de cada uno se vuelve a verificar el MD5 de la copia local; los compartidos por otros no se tocan.
          Recuperable desde la papelera de Drive durante 30 días.
          <div className="actions">
            <button className="danger" onClick={trashBackedUp}>Sí, enviar a la papelera</button>
            <button onClick={() => setConfirmTrash(false)}>No, cancelar</button>
          </div>
        </div>
      )}
      {busy && <div className="busy">{busy}</div>}
      {prog && (
        <div className="summary">
          <progress value={prog.bytesTotal ? prog.bytesDone : prog.done} max={(prog.bytesTotal ? prog.bytesTotal : prog.total) || 1} style={{ width: "100%" }} />
          <div>{prog.done}/{prog.total} archivos{prog.bytesTotal ? ` · ${fmt(prog.bytesDone)} / ${fmt(prog.bytesTotal)}` : ""} · {prog.skipped} omitidos · {prog.errors} errores</div>
          <div className="meta">{prog.finished ? "Terminado" : prog.current}</div>
        </div>
      )}
      {stats && (
        <div className="summary">
          Local: {stats.files} archivos · {stats.duplicate_files} repetidos ({fmt(stats.duplicate_bytes)})
        </div>
      )}
      {cmp && (
        <div className="summary">
          Ya guardado en el PC: {cmp.inLocalCount} archivos ({fmt(cmp.inLocalBytes)}) · Solo en Drive: {cmp.missingCount} ({fmt(cmp.missingBytes)}) · {cmp.noHashCount} sin hash
          <div className="tabs">
            <button className={tab === "local" ? "on" : ""} onClick={() => setTab("local")}>Ya en el PC</button>
            <button className={tab === "missing" ? "on" : ""} onClick={() => setTab("missing")}>Solo en Drive</button>
          </div>
          {tab === "local" && <div className="grid">{cmp.inLocal.map((m) => <div key={m.file.id}><Card f={m.file} /><div className="meta" title={m.localPath}>PC: {m.localPath}</div></div>)}</div>}
          {tab === "missing" && <div className="grid">{cmp.missing.map((f) => <Card key={f.id} f={f} />)}</div>}
        </div>
      )}
      {scan && (
        <>
          <div className="summary">
            Drive: {scan.totalFiles} archivos · {fmt(scan.totalBytes)} · {scan.groups.length} grupos de duplicados ·
            recuperable {fmt(scan.reclaimableBytes)} · {scan.nativeDocs} docs nativos de Google (sin hash)
          </div>
          <div className="tabs">
            <button className={tab === "dups" ? "on" : ""} onClick={() => setTab("dups")}>Duplicados</button>
            <button className={tab === "big" ? "on" : ""} onClick={() => setTab("big")}>Más pesados</button>
          </div>
          {tab === "dups" &&
            scan.groups.slice(0, 100).map((g) => (
              <section key={g.md5} className="group">
                <h3>{g.files.length} copias · {fmt(g.size)} c/u</h3>
                <div className="grid">
                  {g.files.map((f, i) => (
                    <Card key={f.id} f={f} dupOf={i > 0 ? g.files[0] : undefined} />
                  ))}
                </div>
              </section>
            ))}
          {tab === "big" && (
            <div className="grid">{scan.biggest.map((f) => <Card key={f.id} f={f} />)}</div>
          )}
        </>
      )}
      <pre className="log">{log.join("\n")}</pre>
    </main>
  );
}

export default App;
