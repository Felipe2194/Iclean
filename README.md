<div align="center">

# 🧹 Iclean

**App de escritorio para respaldar Google Drive en disco local, deduplicar por MD5 y liberar espacio en Drive de forma verificada.**

![Tauri](https://img.shields.io/badge/Tauri_2-24C8DB?style=flat-square&logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React_19-20232A?style=flat-square&logo=react&logoColor=61DAFB)
![TypeScript](https://img.shields.io/badge/TypeScript-3178C6?style=flat-square&logo=typescript&logoColor=white)
![Google Drive API](https://img.shields.io/badge/Google_Drive_API-4285F4?style=flat-square&logo=googledrive&logoColor=white)

</div>

---

## ✨ Qué hace

- **Login con Google (OAuth 2.0 + PKCE)** y escaneo completo de Drive, con miniaturas.
- **Detección de duplicados** en Drive agrupando por checksum MD5, y comparación **Drive vs. biblioteca local**.
- **Backup** de todo Drive a una carpeta local, exportando también los documentos nativos de Google (Docs, Sheets…), con cancelación.
- **Biblioteca local indexada** con hashing en paralelo (BLAKE3 + Rayon).
- **Liberar espacio de forma segura**: solo manda a la papelera de Drive los archivos cuyo respaldo local fue **verificado por hash**.

## 🏗️ Arquitectura

```mermaid
flowchart LR
    UI[⚛️ React + TypeScript<br/>escaneo · duplicados · backup] -- "invoke() · comandos Tauri" --> R
    subgraph R["🦀 Backend Rust · src-tauri"]
        DR[drive.rs<br/>OAuth · listado · descarga · papelera]
        LB[library.rs<br/>índice local]
        CO[core.rs<br/>hashing paralelo BLAKE3 + Rayon]
    end
    DR <-- "REST · reqwest + rustls" --> G[(Google Drive API)]
    LB --> D[(Biblioteca local<br/>en disco)]
    CO --> D
    DR -- "solo si el MD5 local coincide" --> T[🗑️ Papelera de Drive]
```

```mermaid
sequenceDiagram
    participant U as Usuario
    participant A as Iclean
    participant G as Google Drive
    participant L as Disco local
    U->>A: Backup de todo Drive
    A->>G: listar archivos (md5Checksum)
    A->>G: descargar / exportar docs nativos
    A->>L: guardar en la biblioteca
    A->>L: verificar hash del archivo guardado
    U->>A: Liberar espacio
    A->>G: mover a la papelera solo los verificados
```

## 🚀 Desarrollo

```bash
npm install
npm run tauri dev
```

Requiere Rust y las dependencias de Tauri 2 para tu sistema.

## 🔐 Credenciales de Google

Colocá `client_secret*.json` (credenciales OAuth de tipo "app de escritorio" creadas en Google Cloud Console) en una de estas ubicaciones, en este orden:

1. Carpeta indicada por la variable `ICLEAN_SECRETS`.
2. `%APPDATA%\Iclean\secrets`
3. Una carpeta `secrets/` en el directorio actual o sus padres (ignorada por git).

El token (`drive_token.json`) se guarda junto al `client_secret`. **Nunca lo subas a git.**

---

<div align="center">
Hecho por <a href="https://github.com/Felipe2194">Felipe Giovanardi</a> · <a href="https://www.linkedin.com/in/felipe-giovanardi/">LinkedIn</a>
</div>
