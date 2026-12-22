# quantum-orbital-lab

An interactive 3D page with three simulations: spherical harmonics, the electron cloud of a one-electron atom, and the electron shells of any element from hydrogen to oganesson. You change the quantum numbers, the element or the mix, and the picture, the formula and the explanation change with it.

All the mathematics is written in Rust: Legendre and Laguerre functions, the 3D meshes, the random sampling of electron positions and a self-consistent field solver for atoms. Flask loads the Rust engine as a Python module and serves the page. The browser draws the result with three.js and KaTeX, both included in the repo, so the page needs no internet connection.

The project also has a small MCP server, so an AI agent such as Claude can use the same engine and move the page while you watch.

![A real spherical harmonic with l = 3 and m = 2](docs/img/01-overview.png)

## Why this project

- What does a spherical harmonic look like, and what do `l` and `m` change in it?
- How do you compute one with degree 2,000 without the numbers underflowing?
- Where is the electron in a hydrogen atom, and what does the radial part add to the harmonic?
- How are the shells of a real atom arranged, and how far can a simple model be trusted?

"Spherical harmonics" here means the ordinary scalar functions `Y_l^m`. Tensor spherical harmonics, used for example with gravitational waves, are not included. They could be built on top of this engine.

## Results

Every number below can be reproduced from the repo. The first eight also run live behind the **Accuracy** button of the page.

| Check | Largest error |
|---|---|
| Orthonormality of all 625 real harmonics up to l = 24 | 1.6e-14 |
| Orthonormality of all 625 complex harmonics up to l = 24 | 1.6e-14 |
| Norm of six harmonics at l = 2,000, from m = 0 to m = 2,000 | 8.3e-14 |
| Addition theorem at l = 2,000, relative | 9.0e-11 |
| Orthonormality of the hydrogen radial functions up to n = 12 | 5.9e-15 |
| Norm and mean radius of every hydrogen state up to n = 60, relative | 2.1e-13 |
| Numerical hydrogen levels against -1/(2n²) up to n = 7, relative | 2.5e-9 |
| Total energy of 14 atoms, H to U, against the NIST tables | 6.5e-7 hartree |
| 96 harmonic values up to l = 2,000 against 1,800-digit arithmetic, relative to the peak | 3.9e-11 |
| 50 hydrogen radial values up to n = 60 against 120-digit arithmetic | 4.4e-16 |

Timings on a 4-core 2.1 GHz Xeon, called from Python:

| Work | Time |
|---|---|
| Harmonic surface, l = 3, 18,624 vertices | 1 ms |
| Harmonic surface, l = 100 | 10 ms |
| Cloud of 60,000 electron positions | 9 ms |
| Orbital surface on a 96³ grid | 116 ms |
| Self-consistent field for neon | 14 ms |
| Self-consistent field for gold | 40 ms |
| All 118 elements, one after another | 3.5 s |

### What stood out

- **Rust and C++ are practically tied.** The same two kernels, written in both languages, give identical checksums. C++ with GCC took 6% to 16% less time than Rust, and Rust took 22% to 47% less time than C++ with Clang. The compiler matters more than the language, so I kept everything in Rust: one toolchain, bounds checks, and an engine without a single `unsafe` block of its own.
- **The atom solver agrees with NIST to the last printed digit or the one before it.** That includes uranium, with 92 electrons and 18 subshells.
- **Agreeing with NIST does not mean agreeing with nature.** Both calculations leave relativity out. The section on heavy nuclei shows how much that costs.
- **The worst harmonic error comes from the angle, not from the recurrence.** It appears at l = 2,000 and 0.001 radians from the pole, where the cosine of the angle has already lost digits.

| Kernel, best of 15 runs, one thread | Rust 1.97 | GCC 13.3 | Clang 18.1 |
|---|---|---|---|
| Legendre functions of degree 300 at 199 angles | 21.3 ms | 18.0 ms | 40.4 ms |
| Field and gradient on 1,199 × 800 points | 1.08 ms | 1.02 ms | 1.38 ms |

## What the page does

- **Explains what you see.** The panel on the right describes the current shape in plain words and writes its formula with the numbers already in place.
- **Starts from famous examples.** Eighteen pictures, from the 1s orbital to a mix with the symmetry of a football, open with one click.
- **Shows three pictures of the same thing.** The 3D view comes with a cut through the centre and with the distance curve or the unrolled sphere.
- **Teaches in five steps.** The Learn button goes from a wave on a ball to the gold atom, where the model fails.
- **Compares two views** side by side, turned together and drawn at the same scale.
- **Exports** a PNG, a transparent PNG, a GLB model with colours or an STL file for 3D printing.
- **Shares** any view as a link or QR code, and adapts to a phone.
- **Speaks English and Spanish.** It starts in the language of the browser, and a selector in the top bar changes it.

## Screenshots

| | |
|---|---|
| ![All harmonics up to l = 4](docs/img/02-all-up-to-l4.png) All real harmonics up to l = 4. They turn together, and a click opens one. | ![Icosahedral mix as bumps on a sphere](docs/img/03-icosahedral-relief.png) A mix of l = 6 harmonics with the symmetry of an icosahedron, drawn as bumps on a sphere. |
| ![Complex harmonics coloured by phase](docs/img/04-complex-phase.png) Two complex harmonics added with a 90° phase. The colour is the phase. | ![Electron cloud cut open](docs/img/05-electron-cloud.png) Electron cloud of the hydrogen 4d state, cut open to show the inner node. |
| ![Orbital surface](docs/img/06-orbital-surface.png) The surface that holds the electron 85% of the time. | ![Krypton cut open](docs/img/07-krypton.png) Krypton cut open, one colour per shell. |
| ![Warning on a heavy nucleus](docs/img/08-gold-warning.png) Gold, with the warning for heavy nuclei. | ![Periodic table with the warning levels](docs/img/09-periodic-table.png) The periodic table, coloured by how far the model can be trusted. |
| ![Two hydrogen states side by side](docs/img/13-compare.png) The 2s and 3s states of hydrogen side by side, at the same scale. | ![First step of the Learn mode](docs/img/14-learn.png) The first of the five steps of the Learn mode. |
| ![One 3d orbital of iron](docs/img/10-iron-3d.png) One 3d orbital of iron, from the self-consistent field. | ![Export dialog](docs/img/17-export.png) Images and 3D models of the current view. |
| ![Accuracy report](docs/img/11-accuracy.png) The accuracy report, computed by the running server. | ![Share dialog with a QR code](docs/img/16-share.png) A shared view, with its QR code. |

The same page in Spanish:

![The gold atom with the page in Spanish](docs/img/20-spanish.png)

On a phone the picture stays on top, and the explanation, the controls and the plots move into tabs:

![The page on a phone: a harmonic, gold and the 3s state](docs/img/15-phone.png)

<details>
<summary>Test run</summary>

![Rust and Python tests](docs/img/12-tests.png)

</details>

## Warning for heavy nuclei

The atom solver ignores relativity and gives every electron the same averaged field. For light atoms that is a fair approximation. For heavy ones it is not, and the page says so in a banner above the picture, with a coloured frame around it. Exported PNG images and the answers to an agent carry the same warning. The rule lives in [`engine/src/atom/reliability.rs`](engine/src/atom/reliability.rs):

| Level | Rule | Elements |
|---|---|---|
| No warning | Estimated 1s contraction below 5% | Z = 1 to 42 |
| Take with caution | Contraction of 5% or more | Z = 43 (technetium) to 57 |
| Probably wrong | Contraction of 10% or more, or any f electron | Z = 58 (cerium) to 118 |

The contraction is estimated as `1 - sqrt(1 - (Zα)²)`, with α the fine-structure constant. It is the Bohr-model figure for how much a 1s orbital shrinks because its electron moves close to the speed of light. The exact one-electron Dirac result for the mean radius is two thirds of it, so the estimate errs on the side of warning. The 5% and 10% limits are my choice, not a standard. The f electrons get their own rule because they repel each other too strongly for an averaged field.

Two notes are added when they apply: the element breaks the usual filling order (chromium-like exceptions, noted only from Z = 43), or its configuration is predicted or uncertain (from Z = 103).

NIST also publishes a scalar-relativistic version of the same calculation, which shows the size of the error:

| Atom | Total energy, this model | With relativity (NIST) | Difference | 1s energy difference |
|---|---|---|---|---|
| Xenon, Z = 54 | -7,228.86 | -7,430.57 | 2.7% | 3.7% |
| Gold, Z = 79 | -17,860.79 | -18,963.12 | 5.8% | 9.0% |
| Uranium, Z = 92 | -25,658.42 | -27,899.64 | 8.0% | 12.9% |

Energies are in hartree. The outer electrons suffer too: relativity binds the 6s electron of gold 37% more tightly (-0.222 instead of -0.162), which is part of why gold is yellow.

## Use it with an AI agent

[MCP](https://modelcontextprotocol.io) is an open protocol that gives tools to AI applications. The `agent` folder is an MCP server that runs on your computer over standard input and output. It needs no API key and opens no port.

| Tool | What it does |
|---|---|
| `draw_harmonic` | One harmonic (l, m) or a mix, with its zero lines, norm and parity |
| `draw_hydrogen_orbital` | Any state (n, l, m) up to n = 12, with energy, size and nodes |
| `draw_atom` | Any element, whole or one orbital, with its subshells, energies and the heavy-nucleus warning |
| `change_view` | Colours, cut, shape, cloud or surface of the last view |
| `export_image` | A PNG of the last view inside the chat. Nothing is written to disk |

There is no tool that opens files, runs commands or visits addresses. When the page is open, it shows what the agent draws. You can turn that off under **Agents**.

### Connect Claude Code

Start the project with `docker compose up --build -d`, then run:

```
claude mcp add quantum-orbital-lab -- docker exec -i quantum-orbital-lab python -m agent
```

### Connect Claude Desktop

Open **Settings > Developer > Edit Config** and add this to `claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "quantum-orbital-lab": {
      "command": "docker",
      "args": ["exec", "-i", "quantum-orbital-lab", "python", "-m", "agent"]
    }
  }
}
```

Save, quit Claude completely and open it again. If the file already has an `mcpServers` section, add only the inner entry. The container has to be running before Claude starts.

### Without Docker

Run the local start script once so that `.venv` exists, then point to it with the full path of the repo. On Windows:

```json
{
  "mcpServers": {
    "quantum-orbital-lab": {
      "command": "C:\\path\\to\\quantum-orbital-lab\\.venv\\Scripts\\python.exe",
      "args": ["-m", "agent"],
      "env": { "PYTHONPATH": "C:\\path\\to\\quantum-orbital-lab" }
    }
  }
}
```

On macOS and Linux the command is `/path/to/quantum-orbital-lab/.venv/bin/python`. Use the same method for the page and the agent, both in Docker or both outside, or the agent cannot move the page.

Things to ask:

- *Show me the hydrogen 3d orbital and explain its nodes.*
- *Compare the inner electrons of silver and gold. How far can I trust the numbers?*
- *Draw a mix of l = 0 and l = 1 and send me the picture.*

![Claude Code connected to the server, followed by four tool calls and their answers](docs/img/19-agent-session.png)

The picture shows Claude Code accepting the command above, followed by a session recorded with the MCP Python client against the same container. The answers are shortened. This is the page at the end of that session:

![The page showing the view requested through the agent tools](docs/img/18-agent-page.png)

I checked the server with Claude Code's connection test and the MCP Python client. Other products that accept local MCP servers may work too, depending on the product and the plan. I have not tested ChatGPT or Gemini.

## Share a view with another device

The address bar always holds the current settings, so a link reopens the same picture. A `localhost` link only works on the computer that runs the program, because `localhost` means "this same device" everywhere. **Share** gives a link and a QR code with the network address of your computer instead. Any phone or laptop on the same Wi-Fi can open them while the program runs. There is nothing to restart and no command to run.

The page looks for that address by itself and only offers one after checking that this program answers there. Docker hides the address of the computer from the container, so the search can fail. In that case the page asks for the IPv4 address once and remembers it. The same box is under **The phone does not open it**, in case the page picked the address of a virtual network. On Windows it is under **Settings > Network & internet > Wi-Fi > properties of your network**. If the router gives your computer another address later, the page notices that the old one no longer answers and asks again.

The program is open to your local network by default and has no password. Visitors can look and compute, but they cannot reach your files or change what your screen shows. On a network you do not trust, put `BIND_ADDRESS=127.0.0.1` in `.env` (or `HOST=127.0.0.1` outside Docker) and start again: only your computer can open it then.

For someone outside your Wi-Fi you would need a hosting service or a tunnel, which this repo does not set up.

## Architecture

```mermaid
flowchart LR
    B[Browser<br>three.js, KaTeX, controls] -- HTTP --> F[Flask<br>checks parameters]
    C[Claude or another<br>MCP client] -- stdio --> M[MCP server]
    M -- view to show --> F
    M -- Python call --> P[PyO3 module]
    F -- Python call --> P
    P --> H[Harmonics<br>and surfaces]
    P --> Y[Hydrogen orbitals]
    P --> A[Atoms<br>self-consistent field]
    Y --> S[Sampling<br>and isosurfaces]
    A --> S
    P --> R[Sections, images<br>and 3D models]
    F -- binary arrays --> B
```

```
.
├── engine/                    the Rust crate
│   ├── src/legendre.rs        normalized associated Legendre functions with scaled arithmetic
│   ├── src/harmonics.rs       real and complex harmonics, mixes, analytic gradients
│   ├── src/surface.rs         3D mesh of a harmonic, with normals
│   ├── src/hydrogen.rs        radial functions, energies, moments
│   ├── src/orbital.rs         radial part times harmonic
│   ├── src/sampling.rs        random electron positions drawn from the density
│   ├── src/isosurface.rs      surface of equal density (surface nets)
│   ├── src/section.rs         2D cuts through the centre
│   ├── src/render.rs          images without a browser or a graphics card
│   ├── src/model.rs           STL and GLB files
│   ├── src/quadrature.rs      Gauss-Legendre integration
│   ├── src/atom/              configurations, radial solver, LDA, Slater's rules, warning rule
│   ├── src/validation.rs      the checks behind the Accuracy button
│   ├── src/python.rs          the Python bindings
│   ├── tests/                 Rust tests and high-precision reference values
│   └── examples/benchmark.rs  the Rust half of the speed comparison
├── web/                       Flask app, page, styles, JavaScript modules and translations
├── agent/                     MCP server for AI agents
├── benchmarks/                the C++ half of the speed comparison and its runner
├── scripts/                   start scripts, generator of the reference values
├── tests/                     Python tests of the engine, the API and the MCP server
├── Dockerfile
└── docker-compose.yml
```

## Quick start

With Docker, the same command works in PowerShell and bash:

```
docker compose up --build
```

Open http://localhost:8000. The first build compiles the engine and takes a few minutes. Later starts take seconds.

Without Docker you need Python 3.11 or newer and [Rust](https://rustup.rs) 1.85 or newer. On Windows, Rust also needs the Visual Studio C++ build tools.

PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\run_local.ps1
```

macOS or Linux:

```bash
./scripts/run_local.sh
```

## Useful commands

| What | Command |
|---|---|
| Start in the background | `docker compose up --build -d` |
| Stop | `docker compose down` |
| Run the MCP server by hand | `docker exec -i quantum-orbital-lab python -m agent` |
| Python tests in Docker | `docker compose --profile test run --build --rm test` |
| Rust tests | `cargo test --release --manifest-path engine/Cargo.toml` |
| Python tests, after a local start | `.venv/bin/pytest` or `.venv\Scripts\pytest` |
| Rust against C++ (bash, needs g++ or clang++) | `./benchmarks/run.sh` |
| Regenerate the reference values | `.venv/bin/python scripts/make_reference_values.py` |

## The mathematics

### Spherical harmonics

$$Y_l^m(\theta,\varphi) = (-1)^m \sqrt{\frac{2l+1}{4\pi}\frac{(l-m)!}{(l+m)!}}\; P_l^m(\cos\theta)\, e^{im\varphi}$$

The factorials overflow quickly, so the engine never computes them. It works with functions that are already normalized and climbs from degree `m` to degree `l`:

$$\bar P_l^m = \sqrt{\frac{4l^2-1}{l^2-m^2}}\,\cos\theta\,\bar P_{l-1}^m - \sqrt{\frac{(2l+1)\left((l-1)^2-m^2\right)}{(2l-3)(l^2-m^2)}}\;\bar P_{l-2}^m$$

The starting value contains `sin(θ)` to the power `m`, which underflows a 64-bit float near the poles when `m` is large. The engine stores it as a number times a power of 2⁴⁸⁰ and brings it back to normal range as the recurrence grows. The derivative and the value divided by `sin(θ)` come from the same recurrence, so surface normals are exact at the poles too.

The real form replaces the exponential with √2 cos(mφ) for positive `m` and √2 sin(|m|φ) for negative `m`, without the (-1)^m sign.

**Limit.** Single values are checked up to l = 2,000, and the engine refuses more. The page stops at l = 100, because the mesh needs about eight points per wave and grows with the square of `l`.

### Electron cloud

$$\psi_{nlm}(r,\theta,\varphi) = \sqrt{\left(\frac{2Z}{n}\right)^3\frac{(n-l-1)!}{2n\,(n+l)!}}\; e^{-\rho/2}\rho^l L_{n-l-1}^{2l+1}(\rho)\; Y_l^m(\theta,\varphi), \qquad \rho = \frac{2Zr}{n}$$

This is the exact non-relativistic solution for one electron and a nucleus that does not move. Its energy is `-Z²/(2n²)` hartree, or -13.6 eV for hydrogen in its ground state.

Each point of the cloud is one simulated measurement of the electron's position. The density splits into a function of `r`, one of `θ` and one of `φ`, so each coordinate is drawn from its own distribution. The points are not a path that the electron follows.

The surface view finds the density that encloses the chosen probability from 60,000 sampled points, then builds the surface where the wave function has that size.

### Atoms

With more than one electron there is no exact formula. The default method is a self-consistent field:

1. Start from a guess of the potential.
2. Solve the radial Schrödinger equation for each occupied subshell (Numerov's method on a logarithmic grid of 4,000 points).
3. Add up the electron density and compute the potential it creates: repulsion between electrons, plus exchange and correlation in the local density approximation (Vosko-Wilk-Nusair).
4. Mix the new potential with the previous ones and repeat until it changes by less than 1e-8.

This is density functional theory in its simplest form. It is still an approximation, even for light atoms: it gives hydrogen a total energy of -0.446 hartree instead of the exact -0.5.

The other method, **Slater's screening rules**, is the pencil-and-paper one. Each electron sees a nucleus with a reduced charge, and its orbital is a single hydrogen-like exponential. It is there for comparison. It has no inner nodes and no total energy.

Electron configurations are the observed ground states, including the 19 exceptions up to curium such as chromium, palladium and gold. From lawrencium (Z = 103) on they are uncertain or predicted.

## API

| Endpoint | Returns |
|---|---|
| `GET /api/harmonics/surface?terms=3,2,1,0;2,0,0.5,0&basis=real&part=real&shape=lobes&detail=96` | Mesh of a mix. Each term is `l,m,amplitude,phase in degrees` |
| `GET /api/harmonics/value?terms=3,2&theta=0.7&phi=1.2` | One value, as JSON |
| `GET /api/hydrogen?n=3&l=1&z=1` | Energy, mean radius, nodes and radial curve, as JSON |
| `GET /api/hydrogen/cloud?n=3&l=1&m=0&points=60000&seed=1` | Sampled positions |
| `GET /api/hydrogen/surface?n=3&l=1&m=0&probability=0.9` | Surface of equal density |
| `GET /api/atoms/79?model=scf` | Configuration, energies, warning and radial curves, as JSON |
| `GET /api/atoms/79/whole?filling=averaged` | Positions with the subshell of each point |
| `GET /api/atoms/79/surface?n=5&l=2&m=0` | One orbital of the atom (`cloud` also works) |
| `GET /api/section?mode=hydrogen&n=3&l=1&half_width=30` | Cut through the centre of any view |
| `GET /api/picture.png?mode=atoms&z=36&size=720` | Image of any view, drawn by the engine |
| `GET /api/model.stl?mode=harmonics&terms=3,2,1,0&millimetres=80` | 3D model (`model.glb` also works) |
| `GET /api/qr.svg?text=http://...` | QR code of a link |
| `GET /api/instance`, `GET /api/addresses` | Identifier of the running program, and addresses that may reach it. **Share** uses both |
| `GET /api/elements`, `GET /api/validation`, `GET /healthz` | Element list, accuracy report, health check |

The section, picture and model endpoints take the same parameters as the address bar of the page.

```bash
curl "http://localhost:8000/api/hydrogen?n=2&l=1&z=1"
```

Meshes and clouds travel as binary: a 4-byte header length, a JSON header that names each array, then the arrays as little-endian 32-bit values. Wrong parameters get a 400 answer with the reason.

## Design decisions and trade-offs

- **Rust inside Python instead of a separate Rust server.** Flask and the engine share one process, so there is no second service to start and nothing to copy over a socket. The cost is a compile step before the Python app can run.
- **A real atom solver instead of only effective charges.** Slater's rules take about 80 lines and the self-consistent field about 390, but its results can be checked against published tables.
- **Sampled points instead of volume rendering.** Points show probability the way a measurement would, and they stay usable even when the browser draws without a graphics card. Low-density regions look grainy with few points.
- **Raw arrays instead of JSON.** A fine mesh has hundreds of thousands of numbers. Binary skips the text parsing on both ends.
- **three.js and KaTeX in the repo.** The page works offline and does not change when a CDN does. They add 1.4 MB.
- **Flask was enough for the redesign.** Flask only sends the page and the data. The look comes from plain CSS and JavaScript modules, so there is no front-end framework and no build step.
- **One definition of a view.** The page, the links, the exports and the MCP server read the same parameters through `web/views.py`, so a link from an agent and a link from the address bar mean the same thing.
- **The page asks for the agent's view every 1.5 seconds.** It is simpler than an open connection and cheap for a local page. Only a process on the machine of the server can set that view.
- **The browser checks the shared address.** The container cannot see the network of the computer, but the browser can. It asks each candidate address for the identifier of the running program and keeps the one that answers correctly.
- **English text as the translation key.** The code reads normally, `web/languages/es.json` holds the Spanish, and a test fails when a visible text has no translation. Another language is one more JSON file and one more option in the selector.
- **A small renderer in Rust for the agent's images.** The agent gets a picture even with no browser open. It has simpler lighting than the page.
- **No tuning per processor.** The build targets any 64-bit machine, so the image runs everywhere at the cost of some speed.

## Limitations

- No relativity, no spin polarization and no magnetic interactions. See the section on heavy nuclei.
- Atoms are isolated, neutral and in their ground state. There are no ions, molecules or chemical bonds.
- The orbital energies in the atom table belong to the averaged field. They are not ionization energies.
- With "Averaged over directions" every subshell is drawn as a sphere. "Separate orbitals" fills them one by one following Hund's rule, but the choice of which direction fills first is arbitrary.
- "Enlarge the inner shells" draws distances on a square-root scale. Without it, the inner shells of a heavy atom are too small to see.
- In the surface view, inner nodes narrower than one grid cell can be lost at high `n`.
- The standing wave animation moves every harmonic of a mix at the same frequency. In a real vibrating drop, each degree has its own.
- A whole atom has no 3D model, because it is a cloud without a surface. One orbital of it does.
- GLB files store the colours per vertex. Some viewers ignore them.
- The colours of the atoms follow a fixed palette for up to seven shells. The palette option changes only the positive and negative colours.
- The answers to an agent, the images drawn by the engine and the API errors are in English only.
- Finding the computer's address from Docker depends on how the system resolves its own name. I tested it on Linux, not on Windows, where the page may ask for the address the first time.
- The page needs WebGL 2 and was tested in Chromium.

## Configuration

Copy `.env.example` to `.env` to change a value.

| Variable | Purpose | Default |
|---|---|---|
| `PORT` | Port of the page | `8000` |
| `THREADS` | Requests handled at the same time | `4` |
| `HOST` | Address to listen on, outside Docker only | `0.0.0.0` |
| `BIND_ADDRESS` | Address the Docker port is published on | `0.0.0.0` |
| `PUBLIC_URL` | Address written in shared links | Found by the page |
| `COMPUTER_NAME` | Name used to look for the address from Docker | Windows fills it in |

## Troubleshooting

| Problem | Cause and fix |
|---|---|
| `ports are not available` or `address already in use` | Another program uses port 8000. Put `PORT=8080` in `.env` and start again. |
| `docker: error during connect` on Windows | Docker Desktop is not running. Start it and wait until it says it is running. |
| `429 Too Many Requests` while building | Docker Hub limits anonymous downloads. Wait a while, or run `docker login`. |
| `ModuleNotFoundError: orbital_engine` | The engine is not compiled in this environment. Use the start script, or run `maturin develop --release --manifest-path engine/Cargo.toml` with the virtual environment active. |
| `link.exe not found` on Windows | Install "Desktop development with C++" from the Visual Studio Build Tools. |
| The phone cannot open the shared link | Check that both devices use the same Wi-Fi and that it is not a guest network. On Windows, allow Docker or Python through the firewall for private networks. |
| Share says that this program does not answer at that address | Check the IPv4 address, and that `.env` does not set `BIND_ADDRESS=127.0.0.1`. |
| Part of the page is in another language | The browser is translating it. Turn its translator off and use the selector in the top bar. |
| `container name "/quantum-orbital-lab" is already in use` | Another copy of the project is running. Stop it with `docker rm -f quantum-orbital-lab`. |
| Claude shows the server as failed | The container is not running. Start it with `docker compose up -d` and restart Claude. |
| The agent answers but the page does not move | Turn on **Follow the agent** under **Agents**, and run the page and the agent the same way, both in Docker or both outside. |
| The picture area stays black | The browser has no WebGL 2. Turn on hardware acceleration in its settings. |

## Sources

- Reference energies: [NIST, Atomic Reference Data for Electronic Structure Calculations](https://math.nist.gov/DFTdata/atomdata/tables/79Au.html)
- Ground-state configurations: [Particle Data Group, Electronic structure of the elements](https://pdg.web.cern.ch/2020/reviews/rpp2020-rev-elements-electronic-struct.pdf)
- Picture that started the project: [Spherical harmonics on Wikipedia](https://es.wikipedia.org/wiki/Arm%C3%B3nicos_esf%C3%A9ricos)
