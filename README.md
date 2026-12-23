# hao

**hao** es un instalador, desinstalador y limpiador de caché con interfaz TUI minimalista, hecho 100% en **Rust** (con [ratatui](https://github.com/ratatui/ratatui) + [crossterm](https://github.com/crossterm-rs/crossterm) para la interfaz de terminal y [serde_json](https://github.com/serde-rs/json) para parsear la salida de `npm`).

![language](https://img.shields.io/badge/lenguaje-Rust-orange) ![crate](https://img.shields.io/badge/crate-hao-dea584)

## Qué hace

- **Instalar y desinstalar** paquetes de múltiples gestores, detectados automáticamente:
  - **Pacman** y **AUR** (`paru` / `yay`, autodetectado).
  - **Flatpak** (con limpieza de dependencias no usadas y datos con `--delete-data`).
  - **Node.js**: `npm`, `pnpm` y `bun` (globales), con búsqueda en vivo en el registro de npm.
  - **Rust**: `cargo` (crates instalados y búsqueda en vivo en crates.io).
  - **Python**: `pipx` y `uv tool`.
  - **Go** (`~/go/bin`) y **Ruby** (`gem`).
- **Desinstalación completa con dependencias**: usa `pacman -Rns` / `-Rns` del helper de AUR y muestra exactamente qué paquetes relacionados se van a remover (vía `pacman -Rsp`).
- **Multiselección**: marcá varios paquetes con `Espacio` e instalá/desinstalá todo junto en un solo lote (agrupado por gestor).
- **Limpiador de caché**: escanea `~/.cache/*` (incluyendo apps nuevas que descargues), cachés de Flatpak, AUR, la papelera y `/var/cache/pacman/pkg`; muestra el peso de cada caché y el total liberado tras limpiar.
- **Paquetes del sistema protegidos**: los marca en **rojo** (`■ SYS`) y bloquea su eliminación (grupo `base`, kernel, `systemd`, `glibc`, dependencias del sistema, etc.). Lo desinstalable se muestra con el color del tema activo.
- **Panel de detalles**: nombre, descripción, versión, cómo se usa (binarios, `--help`, `man`, `flatpak run`), tamaño, dependencias y URL.
- **3 temas minimalistas**: `Chill` (rosas suaves), `Coffee` (cafés crema) y `Matcha` (verdes suaves).
- **Buscador** en vivo (`/` o `Ctrl+F`) con contador de coincidencias; en modo Install consulta npm y crates.io con `Enter`.

## Instalación rápida

### Opción 1: compilar desde el repo (requiere Rust)

```bash
git clone https://github.com/tomasherrera-code/hao.git
cd hao
cargo install --path .
```

`cargo install` deja el binario en `~/.cargo/bin/hao`.

### Opción 2: compilar manualmente

```bash
git clone https://github.com/tomasherrera-code/hao.git
cd hao
cargo build --release
sudo cp target/release/hao /usr/local/bin/
```

### Alias recomendado

```bash
echo "alias hao='$(command -v hao)'" >> ~/.zshrc && source ~/.zshrc
```

## Cómo usarlo

```bash
hao
```

| Tecla | Acción |
| --- | --- |
| `↑` / `↓` o `j` / `k` | Mover el cursor (con selección translúcida) |
| `Espacio` | Multiseleccionar paquetes (`[x]`) para operar en lote |
| `Tab` | Alternar entre **Install → Uninstall → Cache Cleaner** |
| `Enter` | Confirmar acción (instalar, desinstalar con deps, o limpiar cachés) |
| `s` / `S` o `0-9` | Filtrar por gestor de paquetes (`0` = todos) |
| `/` o `Ctrl+F` | Buscar (`Enter` en Install busca en npm y crates.io) |
| `Ctrl+U` | Limpiar la búsqueda |
| `x` | Deseleccionar todo |
| `u` | Ver solo paquetes desinstalables |
| `c` | Ir al limpiador de caché (`Espacio` marca, `a` marca todo, `r` re-escanea) |
| `t` | Cambiar tema (Chill → Coffee → Matcha) |
| `r` | Re-escanear paquetes y cachés |
| `q` | Salir |

### Ejemplos típicos

1. **Instalar varios programas**: `hao` → `Tab` a *Install* → buscá con `/` → marcá con `Espacio` → `Enter`.
2. **Desinstalar con dependencias**: `Tab` a *Uninstall* → elegí el programa → el panel muestra `Removes With` → `Enter`.
3. **Liberar espacio**: `c` → revisá el peso de cada caché → `Espacio` para elegir → `Enter` → te muestra exactamente cuánto liberó.

> Al ejecutar acciones, hao sale momentáneamente de la TUI para correr `sudo pacman`, `paru`, `flatpak`, etc. en tu terminal (con prompt de contraseña nativo) y recarga todo al volver.

## Desarrollo

```bash
cargo test          # 15 tests unitarios (parsers, filtros, temas, render)
cargo build --release
```

Estructura: `src/pkg.rs` (detección de gestores y parsing), `src/app.rs` (estado y filtros), `src/cleaner.rs` (escaneo y limpieza de cachés), `src/theme.rs` (temas), `src/ui.rs` (interfaz ratatui), `src/main.rs` (loop de eventos y ejecución de comandos).
