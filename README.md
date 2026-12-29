<img src="docs/img/portada.svg" alt="ICLEAN. Una sola copia de cada foto. Desde donde estén, hacia donde quieras. Escrito en Blood." width="100%">

Tus fotos están en Drive, en iCloud, en dos discos y en una carpeta que se llama "copia de copia".
Iclean las junta en un solo lugar y guarda **una copia de cada una**.

```
> 0,8 MB la línea de órdenes, 1,7 MB la ventana
> cero Electron, cero navegador adentro
> 5 MB de memoria para revisar 2 GB de fotos
> código abierto (MIT), escrito en Blood
```

> [!WARNING]
> **En construcción.** Blood es un lenguaje en etapa pre-alfa y esta versión también. Hoy funcionan
> la búsqueda de copias y la copia entre carpetas y discos. No la uses como única copia de seguridad.

## CÓMO FUNCIONA

De dónde vienen las fotos y a dónde van no cambia nada en el medio.

```
 ORÍGENES (uno o varios)     LÓGICA (una sola)           DESTINO
 iCloud         ─┐    1. listar                    ┌─ Disco local
 Google Drive   ─┤    2. detectar repetidas        ├─ Disco externo
 Disco local    ─┼──► 3. decidir qué falta     ───►├─ Google Drive
 Disco externo  ─┤    4. copiar                    ├─ iCloud
 Otro servicio  ─┘    5. releer y comprobar        └─ Otro servicio
```

- **Repetida quiere decir idéntica**, byte por byte. El nombre no importa.
- **Si una foto está en Drive y en un disco**, sale del disco. No se descarga.
- **Ante la duda, copia.** Nunca descarta algo que no pudo comprobar.
- **Buscar solo lee.** No borra ni mueve nada.

## QUÉ FUNCIONA HOY

| | Estado |
|---|---|
| Buscar copias en una carpeta o disco | **Funciona** |
| Ventana | **Funciona**, primera versión |
| Juntar varias carpetas o discos en uno, sin repetir | **Funciona** en la línea de órdenes, falta en la ventana |
| Google Drive | Escrito, sin probar todavía contra Drive |
| iCloud y otros servicios | En camino |

## LOS NÚMEROS

Los cuatro programas revisan los mismos archivos, en la misma PC, y encuentran las mismas copias.

### Leyendo de un disco externo USB

<img src="docs/img/disco.svg" alt="Tiempo para encontrar copias leyendo de un disco externo USB, por tipo de archivo y programa" width="100%">

### Con los archivos ya en memoria

<img src="docs/img/memoria.svg" alt="Tiempo para encontrar copias con los archivos ya en memoria, por tipo de archivo y programa" width="100%">

### Juntar cuatro carpetas en una

750 archivos, 150 de ellos repetidos, dentro del mismo disco externo. Se cuenta hasta que todo queda
escrito en el disco. Mediana de cuatro vueltas:

| | Tiempo | Archivos que quedan |
|---|---|---|
| **Iclean** | **24,1 s** | **600**, releídos y sin repetidos |
| robocopy | 32,5 s | 750, con los repetidos |

Si no se espera al disco, robocopy devuelve el control en 26,6 s. Los tiempos varían bastante entre
vueltas; están todos en `mediciones/copia-robocopy.json`.

### Tamaño y memoria

<img src="docs/img/peso.svg" alt="Tamaño del programa y memoria máxima de cada programa" width="100%">

**Dónde perdemos todavía:** con miles de archivos chicos, tanto en disco como en memoria. En videos
desde un disco externo empatamos con fclones. Es lo próximo que vamos a mejorar.

<details>
<summary><b>Cómo se midió</b></summary>

- Windows 11, disco externo USB Samsung M3 Portable. Archivos sintéticos y reproducibles, creados con
  `mediciones/datos.cjs` y `mediciones/datos-extra.cjs`.
- Los programas se turnan en cada vuelta y se publica la mediana. En la prueba de disco, Windows
  saca los archivos de la memoria antes de cada corrida.
- fclones con `--min 1`; Czkawka con `-m 1 -H`, sin su caché, para que todos lean todo.
- "Iclean anterior" es solo el motor de la versión en Rust, sin su ventana.
- Mediciones del 29 de diciembre de 2026, sobre versiones de desarrollo de ese mismo día.
- Los resultados crudos están en `mediciones/*.json`. Los gráficos salen de ahí con
  `node mediciones/graficos.cjs`.

</details>

## POR QUÉ BLOOD

[Blood](https://blood-lang.org) es un lenguaje de sistemas de Anomaly. Para un programa que toca tus fotos, sirve para esto:

- **Los permisos están en el código.** Cada función declara si usa el disco, la red o el reloj, y el
  compilador rechaza la que usa algo que no declaró.
- **Nada queda colgado.** Si el programa lanza un proceso y se olvida de cerrarlo, no compila.
- **La regla más importante está verificada.** Un modelo de la papelera se revisa en todos sus
  estados: nada se manda a la papelera sin releer antes la copia.

## USARLO

```
iclean duplicados D:\Fotos
iclean analizar  D:\Fotos E:\Celular C:\Viejas  D:\Todo
iclean copiar    D:\Fotos E:\Celular C:\Viejas  D:\Todo
```

`analizar` dice qué se copiaría y no escribe nada. `copiar` junta todas las carpetas en la última, relee
cada copia y no toca los originales. Si se corta, la próxima vez sigue con lo que falta.

Para compilarlo hacen falta Blood 0.0.26 y Visual Studio Build Tools con C++, el SDK de Windows y Clang:

```
construir.cmd
```

Deja `iclean.exe` e `iclean-ventana.exe` en la carpeta `listo`.

## GOOGLE DRIVE Y TUS DATOS

- **Cada persona conecta su propio Drive, directo con Google.** No hay ningún servidor nuestro en el
  medio, y nadie más ve tus archivos ni tu cuenta.
- **La conexión segura la hace `curl.exe`, que ya viene con Windows.** Es una medida temporal: la
  criptografía de red de Blood todavía no fue auditada. Cuando lo esté, la reemplazamos.
- Las credenciales quedan en tu PC, fuera del repositorio.

## LA VERSIÓN ANTERIOR

La app original, hecha con Tauri, Rust y React, sigue en
[`version-anterior`](version-anterior) mientras la nueva la alcanza. Hace el respaldo completo de
Drive. Desde esa carpeta se inicia con `npm install` y `npm run tauri dev`. Necesita tus
propias credenciales de Google: un `client_secret*.json` de tipo "app de escritorio" en
`%APPDATA%\Iclean\secrets`. **Nunca lo subas a git.**

---

Hecho por [Felipe Giovanardi](https://github.com/Felipe2194) · [LinkedIn](https://www.linkedin.com/in/felipe-giovanardi/)

Licencia [MIT](LICENSE). Iclean es un proyecto independiente. No es un producto de Anomaly, Google ni Apple.
