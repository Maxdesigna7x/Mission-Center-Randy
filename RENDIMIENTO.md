# Mission Center Randy 1.2.0-randy.5

Esta edición carga primero las gráficas y completa los datos por proceso en el siguiente ciclo. La tabla visible recibe filas por lotes y los iconos se decodifican de forma asíncrona. El cierre cancela las actualizaciones pendientes.

El recolector consulta los discos en paralelo y busca modelos de red con un índice de SQLite. Guarda los nombres en el directorio de caché del usuario, dentro de `mission-center-randy/network`. Si cambia la base de datos o el identificador del dispositivo, vuelve a consultar el modelo. La aplicación sigue funcionando sin la extensión de GNOME y no instala un servicio permanente.

Para compilar desde el directorio descomprimido, utiliza `./randy-build.sh` con las dependencias del README. Para probar el código ejecuta `BUILD_ROOT="$PWD" cargo test --locked`. La instalación local se hace con `./install-randy.sh --prebuilt` después de compilar y cerrar la aplicación.

## Integración opcional en 1.2.0-randy.6

Al iniciar, Mission Center lee el historial de Randy Monitor una vez para precargar las gráficas de CPU, RAM y GPU. La barra conserva hasta 60 muestras de un segundo. La duración visible depende del intervalo y del número de puntos configurados en Mission Center. Para intervalos menores se mantiene la última muestra disponible. Se descarta el historial si el último registro tiene más de tres segundos o el formato no es válido. La GPU requiere coincidencia de modelo y una sola GPU en Mission Center. El recolector Magpie sigue proporcionando las lecturas en vivo, los procesos y los servicios.
