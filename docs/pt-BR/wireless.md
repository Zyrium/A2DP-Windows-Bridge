---
title: Cortes e problemas de conexão
layout: default
parent: Início
nav_order: 2.4
---

# Cortes e problemas de conexão
{: .no_toc }

O som falha ou para, a conexão não funciona ou a taxa de bits está mais baixa do que o esperado? Verifique as causas comuns abaixo antes de [relatar o problema](#reporting).

## Conteúdo
{: .no_toc .text-delta }

1. TOC
{:toc}

## Verifique isto primeiro {#checklist}

A maioria dos relatos de "conexão ruim" recebidos até agora tinha uma destas causas. O Bluetooth compartilha a faixa de 2,4 GHz com o Wi-Fi e outros dispositivos sem fio, e os fones intra-auriculares têm antenas minúsculas.

{: .note }
Faça uma verificação de cada vez e ouça por alguns minutos entre uma e outra. Se os cortes pararem, você encontrou a causa. O formulário de relatório de bug tem uma caixa de seleção para cada verificação.

### 1. Desative os outros adaptadores Bluetooth deste PC {#1-turn-off-the-other-bluetooth-adapters-in-this-pc}

O Bluetooth integrado do PC continua transmitindo ao lado do adaptador do BlueCaster. O app dos fones no PC também pode se conectar pelo adaptador integrado, o que cria uma segunda conexão com os fones.

**O que fazer**: desabilite o adaptador integrado no Gerenciador de Dispositivos, pelo menos durante o teste. A tela Início mostra um aviso quando o BlueCaster detecta outro adaptador ativo.

### 2. Deixe os fones com uma única conexão {#2-give-the-headphones-one-connection-only}

Cada conexão ocupa tempo de rádio. Com o multiponto (conexão dupla) ativado, alguns fones também oferecem menos codecs ou uma taxa de bits menor. Os fones Sony desativam o LDAC. O app complementar dos fones também conta, mesmo que você só o use para ver a bateria ou ajustar o EQ.

**O que fazer**, durante o teste:

1. Desative a conexão dupla no app dos fones.
2. Desative o Bluetooth do celular.
3. Feche o app complementar no celular e no PC.
4. Conecte novamente pelo BlueCaster.

### 3. Mude o adaptador de lugar {#3-move-the-adapter}

- Use uma **porta USB 2.0** ou um cabo extensor USB curto. Portas USB 3 emitem ruído na faixa de 2,4 GHz.
- Mantenha o adaptador **longe de outros receptores sem fio**, como os dongles de mouse, teclado e headset.
- Mantenha o adaptador **em linha de visada com os fones**. O que mais ajuda é um cabo extensor que leve o adaptador para cima da mesa.

### 4. Mantenha o Wi-Fi de 2,4 GHz longe da conexão {#4-keep-24-ghz-wi-fi-away-from-the-link}

Conecte este PC a um Wi-Fi de 5 ou 6 GHz. Se puder, faça o mesmo com o celular e os dispositivos próximos.

Com o AFH em Automático, o BlueCaster instrui o adaptador a evitar o canal do Wi-Fi de 2,4 GHz deste PC. Se o PC estiver conectado por cabo, não tiver Wi-Fi ou não estiver na rede de 2,4 GHz do roteador:

1. Descubra o canal na página de administração do roteador ou com um app analisador de Wi-Fi.
2. Se o canal mudar automaticamente, defina um canal fixo no roteador.
3. Insira o canal em **Adaptadores > Rádio > Evitar canais Wi-Fi > Manual**, por exemplo `6` ou `11`.

Em um dos relatos, essa mudança reduziu as perdas do LDAC a 990 kbps de cerca de 1.700 pacotes em 5 minutos para 33 em 15 minutos. Consulte [Qualidade da conexão e AFH](usage#link-quality).

### 5. Deixe folga na conexão {#5-give-the-link-headroom}

Uma conexão Bluetooth transporta, na melhor das hipóteses, pouco mais de 1 Mbps. LDAC a 990 kbps, LHDC V5 a 900 ou 1000 kbps e SBC XQ com bitpool alto quase não deixam espaço para retransmissões. Além disso, fones true wireless repassam o áudio de um fone para o outro.

**O que fazer**:

- Experimente a **ABR** ou um nível abaixo: LDAC 660, LHDC V5 500, SBC XQ com bitpool de 29 a 36.
- Se os cortes continuarem com **SBC ou AAC**, a taxa de bits não é a causa.
- Pareie os fones com um celular e teste o mesmo codec e a mesma taxa de bits no mesmo lugar. Se os cortes também acontecerem lá, o limite está nos fones.

### 6. Atualize o BlueCaster {#6-update-bluecaster}

Várias travadas que pareciam problemas de rádio eram bugs do app, já corrigidos na versão atual ([Atualizações](usage#updates)).

## Como ler a Qualidade da conexão {#link-quality}

**Diagnóstico > Qualidade da conexão** (e o gráfico da tela Início) mostra se o problema está no rádio, no PC ou no app. Anexe ao relatório uma captura de tela feita enquanto o problema acontece.

| O que você vê | O que significa | Aponta para |
|:--|:--|:--|
| **Sinal em relação ao ideal** em cerca de -25 dB ou menos | 0 é o nível ideal do adaptador. Em -30, o som ainda pode tocar, mas sem nenhuma margem | Rádio: distância, seu corpo, posição do adaptador |
| **Fila de envio** cheia, **descartados antes do envio** aumentando, taxa de bits abaixo da do codec | A conexão não consegue transportar essa taxa de bits no momento | Interferência ou taxa de bits alta demais |
| **Salto de frequência (AFH)** oscilando, ou parado em 79 enquanto pacotes são perdidos | O adaptador marca canais como ruins | Interferência: Wi-Fi, outros receptores, um segundo adaptador Bluetooth |
| **Áudio descartado na captura** aumentando, a tela Início mostra **PC ocupado** | O PC não entregou o áudio a tempo | O PC: carga, o dispositivo de captura, um cabo virtual |
| Tudo parece normal, mas o som fica mudo ou falha | A conexão e o PC estão bem | O app ou os fones: relate o problema com o pacote de diagnóstico |

O PC não consegue ver o que chega aos fones. O [teste com receptor par](advanced#receiver) mede o que chega aos fones usando um PC Linux.

## O que os fones decidem {#headphones}

Os fones informam ao BlueCaster quais codecs e taxas de bits aceitam, e o BlueCaster respeita essa informação, assim como o Android. Por isso, "só 400 kbps" ou "o LDAC não aparece" muitas vezes não é um problema de conexão. Para ver o que os fones oferecem, consulte [Verificar o que seus fones oferecem](usage#codec-fallback).

- Os **Huawei FreeBuds** só oferecem LDAC no modo "priorizar a qualidade do som" e com a conexão múltipla desativada. O BlueCaster solicita esse modo quando você escolhe LDAC com a seleção automática desativada.
- **Fones LHDC V5** definem uma taxa de bits máxima, muitas vezes pelo modo escolhido no app deles (por exemplo, 400 kbps no modo de 96 kHz e 1000 kbps no modo de 192 kHz).
- **Fones OPPO**: o BlueCaster solicita Hi-Res quando o LHDC V5 transmite com a ABR desativada e reconecta os fones uma vez. Esse comportamento ainda não foi confirmado em fones reais.
- A **ABR** mantém o LHDC V5 em 400 kbps ou menos, como no Android.
- Um codec que os fones **reservam para outro dispositivo** não aparece enquanto esse dispositivo estiver conectado ([detalhes](usage#sep-in-use)).

## A conexão falha {#connecting}

O erro na tela Início informa o que aconteceu. [Tempos limite de conexão](usage#connection-timeouts) explica cada mensagem. Mensagens relacionadas ao rádio:

| Mensagem | Causa | O que fazer |
|:--|:--|:--|
| **O dispositivo não respondeu** (Page Timeout) | O dispositivo está desligado, fora de alcance ou fora do modo de pareamento. Ou o adaptador está sem firmware carregado | Ligue o dispositivo, aproxime-o ou coloque-o em modo de pareamento. A tela **Adaptadores** mostra o status do firmware |
| **A conexão caiu imediatamente** | Condições de rádio, ou os fones estão ocupados com outro dispositivo | Tente novamente ou mude o adaptador de lugar |
| **Falha na autenticação**, ou `signaling connection failed (0x66)` no registro | Os fones guardaram uma chave de um pareamento anterior, geralmente com o Bluetooth do Windows | Siga as etapas abaixo |
| `(0x67)` no registro | Os fones estão ocupados com outro dispositivo, como um celular com LE Audio ativado | Siga as etapas abaixo |

Em caso de erro de chave ou de dispositivo ocupado:

1. Desconecte os outros dispositivos.
2. Desative o LE Audio no app dos fones.
3. Coloque os fones em modo de pareamento e conecte uma vez.

Verifique também:

- **Adaptador Realtek sem firmware**: a busca não encontra nada e todas as conexões atingem o tempo limite. Confira se o arquivo de firmware é um `.bin` de verdade, e não uma página da web salva.
- **Os fones não se conectam ao celular**: **Desconectar** libera os fones. Se você troca de dispositivo desligando e ligando os fones, desative **Reconectar automaticamente**.

## Como relatar {#reporting}

Se as verificações não encontraram a causa, abra um [relatório de bug](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/new?template=bug_report.yml) e marque o que você já tentou. Para nos ajudar a encontrar a causa:

1. Em **Diagnóstico > Relatar um problema**, defina **Registro detalhado** como **Detalhado (debug)** e reproduza o problema.
2. O **pacote de diagnóstico**: **Pacote de diagnóstico > Salvar…** com **Incluir capturas HCI** ativado e, depois, **Relatar no GitHub**.
3. Uma **captura de tela da Qualidade da conexão** enquanto o problema acontece.
4. Se o problema também acontece com **SBC ou AAC** e com uma **taxa de bits menor**.
5. Suas respostas às perguntas do formulário sobre conexão dupla, outros adaptadores Bluetooth e Wi-Fi.
