# Mission Center Randy

Monitor de recursos para Linux basado en [Mission Center 1.2.0](https://gitlab.com/mission-center-devs/mission-center/-/tree/v1.2.0). Esta edición nativa para Arch Linux tiene su propio ejecutable, recolector, base de datos de hardware, traducciones, configuración y acceso de escritorio. Puede convivir con la aplicación original o funcionar sin ella.

La versión **1.2.0-randy.6** incorpora la carga progresiva de tablas, la caché de dispositivos, el mapa de calor y el historial opcional de [Resource Sidebar](https://github.com/Maxdesigna7x/resource-sidebar). Consulta los [detalles de rendimiento](RENDIMIENTO.md).

## Instalar en Arch Linux

Se necesita internet para descargar dependencias de compilación. Instala las herramientas y compila como usuario normal.

```bash
sudo pacman -S --needed base-devel git rust cmake blueprint-compiler gettext libxml2 python gtk4 libadwaita mesa libdrm systemd iproute2 dconf
git clone https://github.com/Maxdesigna7x/Mission-Center-Randy.git
cd Mission-Center-Randy
./install-randy.sh
```

Abre **Mission Center Randy** desde el menú o ejecuta `~/.local/bin/mission-center-randy`. Si ya tienes el archivo binario para Arch x86-64, entra al directorio descomprimido y usa `./install-randy.sh --prebuilt` para omitir la compilación. Cierra la aplicación antes de actualizarla. No requiere permisos de administrador para ejecutarse.

## Lecturas

- Cada PID de la muestra se asigna una sola vez a Aplicaciones o Procesos. Las cifras de CPU y RAM de la parte superior suman ambas secciones. Los subtotales incluyen también los procesos que quedan fuera de una búsqueda.
- Se usa la RAM proporcional (PSS) de Linux cuando hay acceso y la estimación del recolector en los demás casos. El uso global incluye memoria del kernel y cachés. El muestreo de CPU y el redondeo pueden producir diferencias.
- Red TCP usa ss de iproute2. Suma envío y recepción de conexiones establecidas atribuibles a cada PID. Puede incluir tráfico local y omitir conexiones breves, UDP, QUIC y procesos ajenos. La pestaña Rendimiento muestra la actividad de las interfaces.
- La detección de aplicaciones combina árbol de procesos, identificación del escritorio y grupos de lanzamiento. Las herramientas hijas cuentan dentro de su app. Las aplicaciones web pueden aparecer dentro del navegador. Verifica los PID antes de cerrar procesos.

## Mantenimiento

```bash
git remote add upstream https://gitlab.com/mission-center-devs/mission-center.git
git fetch upstream --tags
BUILD_ROOT="$PWD" cargo test --locked
```

Las actualizaciones oficiales deben revisarse y probarse manualmente. La base es 193e3729. El repositorio incluye el código de [Magpie](https://gitlab.com/mission-center-devs/gng) a5272b3 y [app-rummage](https://gitlab.com/mission-center-devs/app-detection) 26b93b8 en vez de submódulos. Al actualizar revisa esas versiones y los cambios locales. Los scripts de esta edición son randy-build.sh e install-randy.sh. Los archivos de empaquetado originales y [su documentación](README-upstream.md) se mantienen como referencia.

La instalación reside en ~/.local/lib/mission-center-randy con un enlace en ~/.local/bin. El lanzador y los iconos de ~/.local/share usan el identificador io.github.Maxdesigna7x.MissionCenterRandy. Las preferencias son independientes. Si cambia la compatibilidad de las bibliotecas del sistema, vuelve a ejecutar el instalador desde el código.

Licencia GPL-3.0-or-later. Consulta [COPYING](COPYING) y las licencias de los componentes incluidos.
