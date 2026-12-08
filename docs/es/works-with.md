---
title: Funciona con
layout: default
parent: Inicio
nav_order: 2.6
---

# Funciona con
{: .no_toc }

Aplicaciones de terceros que funcionan con BlueCaster, según han informado sus usuarios o sus autores.

{: .warning }
Estas herramientas **no forman parte de BlueCaster**. El proyecto BlueCaster no las crea, no las prueba ni les da soporte, y no asume ninguna responsabilidad sobre ellas. Informe de los problemas al proyecto de cada herramienta.

## Contenido
{: .no_toc .text-delta }

1. TOC
{:toc}

## Aplicaciones y herramientas

| Herramienta | Qué hace con BlueCaster | Requisitos | Licencia | Informado por |
|:--|:--|:--|:--|:--|
| [EncoDeck](https://github.com/TIANLI0/EncoDeck) | Control de auriculares para OPPO, Sony, HUAWEI, Xiaomi y otros ([detalles](#encodeck)) | EncoDeck 1.11.0 o posterior | GPL-3.0 | Su autor, [#194](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/194) |

### EncoDeck

- Muestra la batería y ajusta el control de ruido, el ecualizador y los gestos a través del enlace Bluetooth de BlueCaster.
- Muestra el estado de la transmisión y el códec, inicia y detiene perfiles, ajusta el volumen y ayuda a asignar WinUSB.
- Los ajustes de los auriculares solo se han probado en el emulador hasta ahora.

## Añadir una herramienta

¿Conoce una herramienta que funcione con BlueCaster? Cuéntenoslo en un [issue](https://github.com/SeiyaFunaokaJP/BlueCaster/issues) con su nombre, un enlace, su licencia, lo que hace y las versiones que probó. Aparecer aquí no es una recomendación.

## Para autores de herramientas

Las herramientas se comunican con el núcleo por la misma canalización con nombre que usa la ventana de BlueCaster. [Integración (IPC)](integration) describe el protocolo, los métodos para herramientas, el paso directo RFCOMM y las reglas de compatibilidad. El protocolo aún puede cambiar entre versiones.
