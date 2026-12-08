---
title: Funciona com
layout: default
parent: Início
nav_order: 2.6
---

# Funciona com
{: .no_toc }

Aplicativos de terceiros que funcionam com o BlueCaster, segundo relatos dos usuários ou dos autores dos aplicativos.

{: .warning }
Essas ferramentas **não fazem parte do BlueCaster**. O projeto BlueCaster não desenvolve, não testa nem oferece suporte a elas, e não assume nenhuma responsabilidade por elas. Relate os problemas ao projeto da própria ferramenta.

## Conteúdo
{: .no_toc .text-delta }

1. TOC
{:toc}

## Aplicativos e ferramentas

| Ferramenta | O que faz com o BlueCaster | Requisitos | Licença | Relatado por |
|:--|:--|:--|:--|:--|
| [EncoDeck](https://github.com/TIANLI0/EncoDeck) | Controle de fones de ouvido para OPPO, Sony, HUAWEI, Xiaomi e outros ([detalhes](#encodeck)) | EncoDeck 1.11.0 ou posterior | GPL-3.0 | O autor do EncoDeck, [#194](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/194) |

### EncoDeck

- Mostra a bateria e ajusta o controle de ruído, o equalizador e os gestos pela conexão Bluetooth do BlueCaster.
- Mostra o estado da transmissão e o codec, inicia e para perfis, ajusta o volume e ajuda a atribuir o WinUSB.
- Até agora, as configurações dos fones só foram testadas no emulador.

## Adicionar uma ferramenta

Conhece uma ferramenta que funciona com o BlueCaster? Conte para nós em uma [issue](https://github.com/SeiyaFunaokaJP/BlueCaster/issues) com o nome, o link, a licença, o que a ferramenta faz e as versões que você testou. Constar nesta lista não significa que a recomendamos.

## Para autores de ferramentas

As ferramentas se comunicam com o núcleo pelo mesmo pipe nomeado que a janela do BlueCaster usa. A página [Integração (IPC)](integration) descreve o protocolo, os métodos para ferramentas, a passagem direta de RFCOMM e as regras de compatibilidade. O protocolo ainda pode mudar entre versões.
