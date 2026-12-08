---
title: Actualizar desde versiones anteriores
layout: default
parent: Inicio
nav_order: 1.5
---

# Actualizar desde versiones anteriores
{: .no_toc }

Qué cambia al actualizar desde una versión anterior y cómo se comportaban las versiones anteriores. Si es un usuario nuevo, puede saltarse esta página.

## Contenido
{: .no_toc .text-delta }

1. TOC
{:toc}

---

## Actualizar desde la v1 {#from-v1}

Ejecute el instalador sobre la v1. Los perfiles, los emparejamientos con los auriculares y los archivos de firmware se conservan, así que no hace falta volver a emparejar los auriculares.

- La página **Listo para Instalar** del instalador indica qué versiones anteriores desinstalará primero (la v1, o cualquier 2.0.x).
- Si la v1 está en ejecución, el instalador le pide que la cierre.
- El instalador desinstala la v1, pero conserva la carpeta de configuración.
- Un adaptador que ya tiene WinUSB (instalado con Zadig) lo conserva.
- Si **Iniciar con Windows** estaba activado, Windows inicia ahora la versión nueva.
- En su primer inicio, la v2 copia la configuración de la v1 en `%APPDATA%\BlueCaster\backup\v1\` antes de leerla.
- Si los únicos adaptadores con WinUSB se configuraron con la v1, el desinstalador no tiene registro de ellos. **Restaurar el controlador Bluetooth original** aparece entonces desactivada de forma predeterminada.

## Actualizar desde la 2.0.x (A2DP Windows Bridge) {#from-2x}

BlueCaster 3.0.0 es el nuevo nombre de A2DP Windows Bridge. Ejecute el instalador sobre la 2.0.x instalada. El instalador quita automáticamente la versión anterior y conserva la configuración.

- La entrada del menú Inicio y la de **Iniciar con Windows** pasan a llamarse «BlueCaster».
- En el primer inicio, la 3.0.0 cambia el nombre de la carpeta `%APPDATA%\A2DPWB` a `%APPDATA%\BlueCaster` y ordena los archivos en subcarpetas (consulte [Configuración y archivos](architecture#settings-and-files)).
- `backup\v2\` guarda una copia de la configuración y los emparejamientos de la 2.0.x. Para volver a la 2.0.2, copie esos archivos de nuevo en `%APPDATA%\A2DPWB`.
- Los auriculares pueden seguir mostrando el antiguo nombre Bluetooth «A2DPWB» hasta que los vuelva a emparejar.
- La 3.0.0 cambió el nombre de la canalización con nombre del núcleo. Las herramientas que se comunican con el núcleo deben usar el nombre nuevo (consulte [Integración (IPC)](integration)).

## Configuración de versiones anteriores {#usage-earlier}

### Perfiles y ajustes de códec {#profiles-merge}

- Si la configuración anterior a la 2.0.2 elegía un códec para algún dispositivo, la selección automática empieza desactivada.
- Una calidad guardada por una versión anterior que el códec ya no tiene (Estándar / Móvil de aptX Adaptive, los niveles inferiores de AAC, ...) se carga como Alta.
- Un aptX Adaptive configurado en baja latencia por una versión anterior aparece en la tarjeta **aptX Adaptive LL**.
- Las versiones anteriores permitían crear varios perfiles para un mismo dispositivo. El primer inicio de una versión con la pantalla Códecs conserva el perfil usado más recientemente (o, si no, el primero) e integra en él los demás.
- La integración conserva los ajustes de códec de los demás perfiles (calidad, frecuencia de muestreo, profundidad de bits, ABR, configuración de SBC) para sus códecs. No se conservan sus nombres, orígenes de salida ni tamaños de paquete.
- El `profiles.json` original se guarda una vez como `profiles-before-codecs.json` en la carpeta de configuración.
- El **Orden de la selección automática…** de las versiones preliminares de 2.0.2 (un único orden para todos los dispositivos, en el modo de desarrollador) ya no se usa: ahora cada dispositivo tiene su propio orden.

### Cambio a otro códec {#codec-fallback-earlier}

- Las versiones anteriores tenían en su lugar la opción **Usar otro códec compatible si este no está disponible**. Ahora el cambio a otro códec está siempre activado.
- Algunas versiones preliminares de 2.0.2 pasaban al códec siguiente por debajo del elegido, en lugar de al mejor.

### Tamaño máximo del paquete multimedia {#max-packet-earlier}

- El tamaño del paquete era antes un ajuste del perfil (en **Avanzado**). Cada dispositivo conserva el valor del perfil que se mantuvo para él (consulte [Perfiles y ajustes de códec](#profiles-merge)).
- Los perfiles guardados por la v1 anterior a la 1.1 toman el valor global que estaba configurado entonces.

### Códec de LE Audio {#le-audio-earlier}

- Las versiones anteriores usaban LC3 LL de forma predeterminada y no lo guardaban al elegirlo. Un dispositivo que tenía LC3 LL empieza ahora con LC3.
- Un dispositivo configurado en LC3 lo conserva.

### Iniciar con Windows {#autostart-v1}

Al instalar la v2 sobre la v1 se activa **Iniciar en la bandeja**, porque la v1 siempre se iniciaba en la bandeja.

### Volumen {#volume-earlier}

Las versiones anteriores permitían que un dispositivo siguiera el volumen de otro dispositivo de salida (en el modo de desarrollador). Esa opción ya no se usa.

### Emparejamientos {#pairings-v1}

La v2 lee las claves de enlace que guardó la v1, así que los auriculares emparejados con la v1 se reconectan sin volver a emparejarlos.

## Notas de hardware de versiones anteriores {#hardware-earlier}

- **Llave RTL8761B genérica (0BDA:A729)**: se detecta automáticamente desde la 2.0.2. En versiones anteriores, elija RTL8761BU como chip.
- **Realtek RTL8852BE integrado (0BDA:4853)**: se reconoce desde la 2.0.2-beta.1.
- **ASUS BT400**: informado en la v1 (1.0.12–1.0.17) con Windows 10 22H2.
- **Adaptador «MA530»**: informado en la v1.0.9. **Llaves UGREEN Bluetooth 5.4 y 6.0**: informadas en la 2.0.1.
- **Grado GW100x**: la 1.0.9 no tenía codificador aptX Adaptive y enviaba aptX clásico.
- **LHDC V5**: se confirmó por primera vez a 1000 kbps / 192 kHz en la v1.1.1-beta.1 ([#50](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/50)). La v2 usa el mismo codificador.
- **aptX Adaptive**: se confirmó por primera vez con unos EarFun Air Pro 4+ a 48 kHz en la 2.0.2-beta.6 ([#86](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/86)).
- **OPPO Enco Free4**: la petición única de Hi-Res de la 2.0.2-beta.18 aún no se ha confirmado con estos auriculares.
- **Huawei FreeBuds Pro 4**: en la 1.0.16 solo ofrecían SBC y AAC. Las versiones posteriores los pasan al modo «prioridad a la calidad de sonido» cuando se elige LDAC.
- **Huawei FreeBuds Neo**: en la 2.0.1 solo ofrecían SBC y AAC. LDAC funciona desde la 2.0.2-beta.13.
- **EDIFIER W820NB**: LDAC fallaba en la 1.0.16. La 1.0.17 incluyó una corrección, pero aún no se ha confirmado.
- **EncoDeck**: el paso directo RFCOMM para los ajustes de los auriculares requiere BlueCaster 2.0.2-beta.10 o posterior.

## Informes sobre el lado inalámbrico hasta ahora {#wireless-reports}

### Errores de la aplicación que parecían problemas de radio {#wireless-app-bugs}

Todos están corregidos en la versión actual:

- La 2.0.1 enviaba el audio más rápido que en tiempo real cuando un cable virtual lo entregaba tarde. Se oían segundos de sonido y de silencio alternos.
- Tras Desconectar > Conectar, la transmisión se entrecortaba hasta reiniciar la aplicación.
- Una pila Bluetooth obsoleta se negaba a conectar tras la suspensión, una sesión larga o muchos reinicios.
- Antes de la 2.0.2, Desconectar mantenía el enlace, así que los auriculares no podían conectarse a un teléfono.

### Qué resultaron ser los informes {#reports}

Todos los informes sobre el lado inalámbrico recibidos hasta ahora, agrupados según su causa final.

| Causa | Informes | Ejemplos |
|:--|:--|:--|
| **Entorno**: la radio, la colocación, otro dispositivo | Alrededor de un tercio | Wi-Fi de 2.4 GHz en los mismos canales, un receptor de ratón gaming junto al adaptador, un segundo adaptador Bluetooth activo, conexión doble y una app complementaria en ejecución, una tasa de bits sin margen en auriculares true wireless, una señal débil de unos auriculares de botón pequeños, un archivo de firmware que era una página web guardada |
| **Auriculares**: lo que ofrecen a un PC | Alrededor de un cuarto | LDAC solo tras el modo de calidad de sonido de Huawei, LHDC V5 limitado a 400 kbps por el modo propio de los auriculares, Hi-Res configurado por el protocolo de OPPO, un códec reservado para el teléfono |
| **Aplicación**: un error de BlueCaster, todos corregidos | Menos de la mitad | Audio enviado más rápido que en tiempo real con un cable virtual, tirones tras Desconectar > Conectar, una pila Bluetooth obsoleta tras la suspensión o muchos reinicios, el enlace mantenido tras Desconectar, auriculares que inician la conexión tomados por una clave incorrecta, una caché de códecs que ocultaba LDAC, adaptadores no reconocidos (un chip, una clase USB, una vinculación de controlador que aún no estaba activa) |

Lo que destaca:

- **Los tirones y los cortes se reparten casi a partes iguales** entre la aplicación (errores de temporización en la 2.0.1 y las primeras betas de la 2.0.2) y el entorno. Los dos casos de interferencias medidos muestran lo mismo: la tasa de bits enviada cae a entre 550 y 800 kbps, la cola de envío se llena y el mapa de canales del adaptador llega a 79 de 79.
- **Los problemas de conexión fueron sobre todo de la aplicación**, y casi todos en el mismo caso: los auriculares abren ellos mismos la conexión al encenderse. El emulador de Bluetooth no puede reproducir ese caso, así que estas correcciones se basan en los registros de los usuarios.
- **«Falta un códec» y «tasa de bits bloqueada» eran cosa de los auriculares**, que deciden qué ofrecer a un PC, normalmente según su app complementaria.
- Algunos problemas **parecían de radio pero no lo eran**: silencio con AAC en un modelo (el formato de trama), la salida de Windows que se quedó en el cable virtual después de apagar los auriculares, unos segundos de sonido por los altavoces mientras un cambio de códec se reconecta y sonido también en unos auriculares con cable (así funciona el Loopback del sistema).

### Hallazgos detrás de la lista de comprobación {#wireless-findings}

- **Segundo adaptador y conexión doble**: un probador veterano señaló estas dos causas de las conexiones inestables y los cambios de códec. Los cambios de códec fueron mucho más fluidos al desconectar la app complementaria.
- Unos auriculares rechazaron una primera conexión mientras seguían conectados a un teléfono con LE Audio activado.
- Un receptor de ratón gaming junto al adaptador, en un PC sin adaptador Wi-Fi que guiara el AFH, limitó el enlace a unos 750 kbps. El adaptador marcó como malos hasta 46 de los 79 canales. En ese enlace, todo lo que pasaba de 500 kbps se cortaba, mientras que ABR no tuvo ningún corte.
- Unos auriculares de botón a un metro del adaptador seguían teniendo una señal débil, suficiente para un corte cada pocos minutos cerca del límite de la tasa de bits.
- SBC XQ por encima del bitpool 36 se quedó en silencio en unos auriculares de botón económicos cuya capacidad SBC permitía 53. En esos mismos auriculares, LHDC V5 se cortaba de forma aleatoria, mientras que LDAC era estable.
- Un enlace limpio sí puede con una tasa de bits alta: el adaptador integrado de un portátil transmitió LDAC 990 kbps durante 5 minutos sin perder ningún paquete.
