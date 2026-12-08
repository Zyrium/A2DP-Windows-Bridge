---
title: Cortes y problemas de conexión
layout: default
parent: Inicio
nav_order: 2.4
---

# Cortes y problemas de conexión
{: .no_toc }

¿El sonido se corta o se detiene, la conexión falla o la tasa de bits es menor de lo esperado? Revise las causas habituales que se indican a continuación antes de [informar](#reporting).

## Contenido
{: .no_toc .text-delta }

1. TOC
{:toc}

## Compruebe esto primero {#checklist}

La mayoría de los informes de «mala conexión» recibidos hasta ahora se debían a una de estas causas. Bluetooth comparte la banda de 2.4 GHz con la Wi-Fi y otros dispositivos inalámbricos, y los auriculares de botón tienen antenas muy pequeñas.

{: .note }
Pruebe las comprobaciones de una en una y escuche unos minutos entre una y otra. Si los cortes desaparecen, habrá encontrado la causa. El formulario de informe de errores tiene una casilla para cada comprobación.

### 1. Apague los demás adaptadores Bluetooth de este PC {#1-turn-off-the-other-bluetooth-adapters-in-this-pc}

El Bluetooth integrado del PC sigue transmitiendo junto al adaptador de BlueCaster. La app de los auriculares en el PC también puede conectarse a través del adaptador integrado, lo que da a los auriculares un segundo enlace.

**Qué hacer**: deshabilite el adaptador integrado en el Administrador de dispositivos, al menos durante la prueba. Inicio muestra un aviso cuando BlueCaster detecta otro adaptador activo.

### 2. Deje a los auriculares una sola conexión {#2-give-the-headphones-one-connection-only}

Cada conexión consume tiempo de radio. Mientras el multipunto (conexión doble) está activado, algunos auriculares también ofrecen menos códecs o una tasa de bits menor. Los auriculares Sony desactivan LDAC. La app complementaria de los auriculares también cuenta, aunque solo la use para la batería o el ecualizador.

**Qué hacer**, para la prueba:

1. Desactive la conexión doble en la app de los auriculares.
2. Apague el Bluetooth del teléfono.
3. Cierre la app complementaria en el teléfono y en el PC.
4. Vuelva a conectar desde BlueCaster.

### 3. Cambie de sitio el adaptador {#3-move-the-adapter}

- Use un **puerto USB 2.0** o un cable alargador USB corto. Los puertos USB 3 radian ruido en la banda de 2.4 GHz.
- Mantenga el adaptador **lejos de otros receptores inalámbricos**, como los de ratones, teclados y auriculares inalámbricos.
- Mantenga el adaptador **a la vista de los auriculares**. Lo que más ayuda es un cable alargador que suba el adaptador a la mesa.

### 4. Mantenga la Wi-Fi de 2.4 GHz lejos del enlace {#4-keep-24-ghz-wi-fi-away-from-the-link}

Conecte este PC a una Wi-Fi de 5 o 6 GHz. Si puede, haga lo mismo con el teléfono y los dispositivos cercanos.

Con AFH en Automático, BlueCaster indica al adaptador que evite el canal de la Wi-Fi de 2.4 GHz de este PC. Si el PC está conectado por cable, no tiene Wi-Fi o no está en la red de 2.4 GHz del router:

1. Averigüe el canal del router en su página de administración o con una app de análisis Wi-Fi.
2. Si el canal cambia automáticamente, fije un canal en el router.
3. Escriba el canal en **Adaptador > Radio > Evitar canales Wi-Fi > Manual**, por ejemplo `6` u `11`.

En un informe, esto redujo las pérdidas de LDAC 990 kbps de unos 1.700 paquetes en 5 minutos a 33 en 15 minutos. Consulte [Calidad del enlace y AFH](usage#link-quality).

### 5. Deje margen al enlace {#5-give-the-link-headroom}

En el mejor de los casos, un enlace Bluetooth transporta poco más de 1 Mbps. LDAC 990 kbps, LHDC V5 a 900 o 1000 kbps y SBC XQ con un bitpool alto apenas dejan sitio para las retransmisiones. Los auriculares true wireless, además, reenvían el audio de un auricular al otro.

**Qué hacer**:

- Pruebe **ABR**, o un nivel menos: LDAC 660, LHDC V5 500, SBC XQ con bitpool de 29 a 36.
- Si los cortes persisten con **SBC o AAC**, la causa no es la tasa de bits.
- Empareje los auriculares con un teléfono y pruebe el mismo códec y la misma tasa de bits en el mismo sitio. Si también se cortan, el límite está en los auriculares.

### 6. Actualice BlueCaster {#6-update-bluecaster}

Varios tirones que parecían problemas de radio eran errores de la aplicación, ya corregidos en la versión actual ([Actualizaciones](usage#updates)).

## Cómo leer Calidad del enlace {#link-quality}

**Diagnóstico > Calidad del enlace** (y el gráfico de Inicio) muestra si el problema está en la radio, en el PC o en la aplicación. Adjunte al informe una captura de pantalla hecha mientras ocurre el problema.

| Qué ve | Qué significa | Apunta a |
|:--|:--|:--|
| **Señal respecto al ideal** en unos -25 dB o menos | 0 es el nivel ideal del adaptador. Con -30 aún puede sonar, pero sin margen | Radio: distancia, su cuerpo, colocación del adaptador |
| **Cola de envío** llena, **paquetes descartados antes del envío** en aumento, tasa de bits por debajo de la del códec | El enlace no puede transportar esta tasa de bits ahora mismo | Interferencias, o una tasa de bits demasiado alta |
| **Salto de frecuencia (AFH)** dando saltos, o fijo en 79 mientras se pierden paquetes | El adaptador marca canales como malos | Interferencias: Wi-Fi, otros receptores, un segundo adaptador Bluetooth |
| **Audio descartado en la captura** en aumento, Inicio indica **PC ocupado** | El PC no entregó el audio a tiempo | El PC: la carga, el dispositivo de captura, un cable virtual |
| Todo parece normal, pero hay silencio o tirones | El enlace y el PC están bien | La aplicación o los auriculares: infórmelo con el paquete de diagnóstico |

El PC no puede ver lo que llega a los auriculares. La [prueba con receptor par](advanced#receiver) lo mide con un PC con Linux.

## Lo que deciden los auriculares {#headphones}

Los auriculares indican a BlueCaster qué códecs y tasas de bits aceptan, y BlueCaster lo respeta, igual que Android. Por eso, «solo me da 400 kbps» o «falta LDAC» no suele ser un problema del enlace. Para ver qué ofrecen, consulte [Comprobar qué ofrecen sus auriculares](usage#codec-fallback).

- Los **Huawei FreeBuds** solo ofrecen LDAC en el modo «priorizar la calidad de sonido» y con la multiconexión desactivada. BlueCaster pide ese modo cuando elige LDAC con la selección automática desactivada.
- Los **auriculares LHDC V5** fijan una tasa de bits máxima, a menudo según el modo de su app (por ejemplo, 400 kbps en el modo de 96 kHz y 1000 kbps en el de 192 kHz).
- **Auriculares OPPO**: BlueCaster pide Hi-Res cuando LHDC V5 transmite con ABR desactivado, y se reconecta una vez. Aún no se ha confirmado con auriculares reales.
- **ABR** mantiene LHDC V5 en 400 kbps o menos, como en Android.
- Un códec que los auriculares **reservan para otro dispositivo** no aparece mientras ese dispositivo está conectado ([detalles](usage#sep-in-use)).

## La conexión falla {#connecting}

El error de Inicio indica qué ha pasado. [Tiempos de espera de conexión](usage#connection-timeouts) explica cada mensaje. Los mensajes relacionados con la radio:

| Mensaje | Causa | Qué hacer |
|:--|:--|:--|
| **El dispositivo no respondió** (Page Timeout) | El dispositivo está apagado, fuera de alcance o no está en modo de emparejamiento. O el adaptador no tiene firmware cargado | Encienda el dispositivo, acérquelo o póngalo en modo de emparejamiento. **Adaptador** muestra el estado del firmware |
| **La conexión se cortó enseguida** | Condiciones de radio, o los auriculares están ocupados con otro dispositivo | Vuelva a intentarlo o cambie de sitio el adaptador |
| **Error de autenticación**, o `signaling connection failed (0x66)` en el registro | Los auriculares conservan una clave de un emparejamiento anterior, normalmente con el Bluetooth de Windows | Consulte los pasos siguientes |
| `(0x67)` en el registro | Los auriculares están ocupados con otro dispositivo, por ejemplo un teléfono con LE Audio activado | Consulte los pasos siguientes |

Si el error es de clave o de dispositivo ocupado:

1. Desconecte los demás dispositivos.
2. Desactive LE Audio en la app de los auriculares.
3. Ponga los auriculares en modo de emparejamiento y conecte una vez.

Compruebe también:

- **Adaptador Realtek sin firmware**: la búsqueda no encuentra nada y cada conexión agota el tiempo de espera. Asegúrese de que el archivo de firmware es un `.bin` de verdad y no una página web guardada.
- **Los auriculares no se conectan al teléfono**: **Desconectar** los libera. Si cambia de dispositivo apagando y encendiendo los auriculares, desactive **Reconectar automáticamente**.

## Cómo informar {#reporting}

Si las comprobaciones no han dado con la causa, abra un [informe de error](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/new?template=bug_report.yml) y marque lo que haya probado. Para ayudarnos a encontrar la causa:

1. En **Diagnóstico > Informar de un problema**, ponga **Registro detallado** en **Detallado (debug)** y reproduzca el problema.
2. El **paquete de diagnóstico**: **Paquete de diagnóstico > Guardar…** con **Incluir capturas HCI** activado y, después, **Informar en GitHub**.
3. Una **captura de pantalla de Calidad del enlace** mientras ocurre el problema.
4. Si también ocurre con **SBC o AAC**, y con una **tasa de bits menor**.
5. Sus respuestas a las preguntas del formulario sobre la conexión doble, otros adaptadores Bluetooth y la Wi-Fi.
