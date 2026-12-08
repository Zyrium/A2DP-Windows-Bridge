---
title: Atualizar de versões anteriores
layout: default
parent: Início
nav_order: 1.5
---

# Atualizar de versões anteriores
{: .no_toc }

O que muda ao atualizar de uma versão mais antiga e como as versões anteriores se comportavam. Se você é um usuário novo, pode pular esta página.

## Conteúdo
{: .no_toc .text-delta }

1. TOC
{:toc}

---

## Atualizar da v1 {#from-v1}

Execute o instalador sobre a v1. O instalador mantém perfis, pareamentos de fones de ouvido e arquivos de firmware, então você não precisa parear os fones novamente.

- A página **Pronto pra Instalar** do instalador lista as versões anteriores que ele vai desinstalar primeiro (a v1 ou qualquer 2.0.x).
- Se a v1 estiver em execução, o instalador pede que você a feche.
- O instalador desinstala a v1, mas mantém a pasta de configurações.
- Um adaptador que já tem o WinUSB (instalado pelo Zadig) continua com ele.
- Se **Iniciar com o Windows** estava ativado, o Windows passa a iniciar a nova versão.
- Na primeira inicialização, a v2 copia as configurações da v1 para `%APPDATA%\BlueCaster\backup\v1\` antes de lê-las.
- Se os únicos adaptadores com WinUSB foram configurados com a v1, o desinstalador não tem registro deles. Nesse caso, **Restaurar o driver Bluetooth original** vem desmarcada por padrão.

## Atualizar da 2.0.x (A2DP Windows Bridge) {#from-2x}

O BlueCaster 3.0.0 é o novo nome do A2DP Windows Bridge. Execute o instalador sobre a 2.0.x instalada. O instalador remove a versão antiga automaticamente e mantém suas configurações.

- O atalho do menu Iniciar e a entrada de **Iniciar com o Windows** passam a se chamar "BlueCaster".
- Na primeira inicialização, a 3.0.0 renomeia a pasta `%APPDATA%\A2DPWB` para `%APPDATA%\BlueCaster` e organiza os arquivos em subpastas (consulte [Configurações e arquivos](architecture#settings-and-files)).
- A pasta `backup\v2\` guarda uma cópia das configurações e dos pareamentos da 2.0.x. Para voltar à 2.0.2, copie esses arquivos de volta para `%APPDATA%\A2DPWB`.
- Os fones podem continuar mostrando o nome Bluetooth antigo "A2DPWB" até você pareá-los novamente.
- A 3.0.0 mudou o nome do pipe nomeado do núcleo. Ferramentas que se comunicam com o núcleo precisam usar o novo nome (consulte [Integração (IPC)](integration)).

## Configurações de versões anteriores {#usage-earlier}

### Perfis e configurações de codec {#profiles-merge}

- Configurações anteriores à 2.0.2 que escolhiam um codec para algum dispositivo começam com a seleção automática desativada.
- Uma qualidade salva por uma versão anterior que o codec não tem mais (Standard / Mobile do aptX Adaptive, os níveis mais baixos do AAC, ...) é carregada como Alta.
- Um aptX Adaptive configurado em baixa latência por uma versão anterior aparece no cartão **aptX Adaptive LL**.
- Versões anteriores permitiam criar vários perfis para um mesmo dispositivo. Na primeira inicialização de uma versão com a tela Codecs, o BlueCaster mantém o perfil usado mais recentemente (ou, se não houver, o primeiro) e mescla os outros nele.
- A mesclagem mantém as configurações de codec dos outros perfis (qualidade, taxa de amostragem, profundidade de bits, ABR, configuração do SBC) para os codecs deles. Os nomes, as origens e os tamanhos de pacote desses perfis não são mantidos.
- O `profiles.json` original é salvo uma única vez como `profiles-before-codecs.json` na pasta de configurações.
- A **Ordem da seleção automática…** das versões de pré-lançamento da 2.0.2 (uma única ordem para todos os dispositivos, no modo de desenvolvedor) não é mais usada: agora cada dispositivo tem a própria ordem.

### Troca para outro codec {#codec-fallback-earlier}

- Versões anteriores tinham, no lugar disso, a opção **Usar outro codec compatível se este não estiver disponível**. Agora a troca para outro codec está sempre ativada.
- Algumas versões de pré-lançamento da 2.0.2 passavam para o codec imediatamente abaixo do escolhido, e não para o melhor.

### Tamanho máximo do pacote de mídia {#max-packet-earlier}

- O tamanho do pacote era antes uma configuração do perfil (em **Avançado**). Cada dispositivo recebe o valor do perfil que ficou após a mesclagem (consulte [Perfis e configurações de codec](#profiles-merge)).
- Perfis salvos pela v1 antes da 1.1 recebem o valor que estava configurado globalmente na época.

### Codec do LE Audio {#le-audio-earlier}

- Versões anteriores usavam LC3 LL como padrão e não salvavam essa escolha. Um dispositivo que estava com LC3 LL agora começa com LC3.
- Um dispositivo configurado com LC3 continua com ele.

### Iniciar com o Windows {#autostart-v1}

Instalar a v2 sobre a v1 ativa **Iniciar na área de notificação**, porque a v1 sempre iniciava na área de notificação.

### Volume {#volume-earlier}

Versões anteriores permitiam que um dispositivo acompanhasse o volume de outro dispositivo de saída (no modo de desenvolvedor). Essa opção não é mais usada.

### Pareamentos {#pairings-v1}

A v2 lê as chaves de link que a v1 salvou, então fones pareados com a v1 se reconectam sem precisar parear novamente.

## Notas de hardware de versões anteriores {#hardware-earlier}

- **Adaptador RTL8761B genérico (0BDA:A729)**: detectado automaticamente desde a 2.0.2. Em versões anteriores, escolha RTL8761BU como chip.
- **Realtek RTL8852BE integrado (0BDA:4853)**: reconhecido desde a 2.0.2-beta.1.
- **ASUS BT400**: relatado na v1 (1.0.12–1.0.17) no Windows 10 22H2.
- **Adaptador "MA530"**: relatado na v1.0.9. **Adaptadores UGREEN Bluetooth 5.4 e 6.0**: relatados na 2.0.1.
- **Grado GW100x**: a 1.0.9 não tinha codificador aptX Adaptive e enviava aptX clássico.
- **LHDC V5**: confirmado pela primeira vez a 1000 kbps / 192 kHz na v1.1.1-beta.1 ([#50](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/50)). A v2 usa o mesmo codificador.
- **aptX Adaptive**: confirmado pela primeira vez em fones EarFun Air Pro 4+ a 48 kHz na 2.0.2-beta.6 ([#86](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/86)).
- **OPPO Enco Free4**: a solicitação única de Hi-Res da 2.0.2-beta.18 ainda não foi confirmada nesses fones.
- **Huawei FreeBuds Pro 4**: ofereciam apenas SBC e AAC na 1.0.16. As versões posteriores colocam esses fones no modo "prioridade à qualidade de som" quando o LDAC é escolhido.
- **Huawei FreeBuds Neo**: ofereciam apenas SBC e AAC na 2.0.1. O LDAC funciona desde a 2.0.2-beta.13.
- **EDIFIER W820NB**: o LDAC falhava na 1.0.16. Uma correção saiu na 1.0.17, mas ainda não foi confirmada.
- **EncoDeck**: a passagem RFCOMM para as configurações dos fones requer o BlueCaster 2.0.2-beta.10 ou posterior.

## Relatos sobre a conexão sem fio até agora {#wireless-reports}

### Bugs do aplicativo que pareciam problemas de rádio {#wireless-app-bugs}

Todos foram corrigidos na versão atual:

- A 2.0.1 enviava o áudio mais rápido que o tempo real quando um cabo virtual o entregava com atraso. Isso causava segundos alternados de som e silêncio.
- Depois de Desconectar > Conectar, a transmissão travava até o aplicativo ser reiniciado.
- Uma pilha Bluetooth em estado inconsistente recusava conexões depois da suspensão, de uma sessão longa ou de muitas reinicializações.
- Antes da 2.0.2, Desconectar mantinha o link, então os fones não conseguiam se conectar a um celular.

### O que os relatos acabaram sendo {#reports}

Todos os relatos relacionados à conexão sem fio até agora, agrupados pela causa encontrada no fim.

| Causa | Relatos | Exemplos |
|:--|:--|:--|
| **Ambiente**: o rádio, o posicionamento, outro dispositivo | Cerca de um terço | Wi-Fi de 2,4 GHz nos mesmos canais, um receptor de mouse gamer ao lado do adaptador, um segundo adaptador Bluetooth ativo, conexão dupla e um aplicativo complementar em execução, uma taxa de bits sem margem em fones true wireless, sinal fraco de fones intra-auriculares pequenos, um arquivo de firmware que era uma página da web salva |
| **Fones**: o que eles oferecem a um PC | Cerca de um quarto | LDAC só depois do modo de qualidade de som da Huawei, LHDC V5 limitado a 400 kbps pelo modo próprio dos fones, Hi-Res configurado pelo protocolo da OPPO, um codec reservado para o celular |
| **Aplicativo**: um bug do BlueCaster, todos corrigidos | Menos da metade | Áudio enviado mais rápido que o tempo real com um cabo virtual, travamentos depois de Desconectar > Conectar, uma pilha Bluetooth inconsistente depois da suspensão ou de muitas reinicializações, o link mantido depois de Desconectar, fones que iniciam a conexão tratados por engano como chave errada, um cache de codecs que escondia o LDAC, adaptadores não reconhecidos (um chip, uma classe USB, uma associação de driver que ainda não estava ativa) |

O que se destaca:

- **Travamentos e interrupções se dividem quase igualmente** entre o aplicativo (bugs de temporização na 2.0.1 e nas primeiras betas da 2.0.2) e o ambiente. Os dois casos de interferência medidos têm o mesmo padrão: a taxa de bits enviada cai para 550 a 800 kbps, a fila de envio enche e o mapa de canais do adaptador chega a 79 de 79.
- **Os problemas de conexão vinham principalmente do aplicativo**, quase todos no mesmo cenário: os fones abrindo a conexão por conta própria depois de ligados. O emulador de Bluetooth não consegue reproduzir esse cenário, então essas correções dependem dos registros dos usuários.
- **"Codec ausente" e "taxa de bits travada" vinham dos fones**, que decidem o que oferecer a um PC, geralmente conforme o aplicativo complementar deles.
- Alguns problemas **pareciam de rádio, mas não eram**: silêncio com AAC em um modelo (o formato de quadro), a saída do Windows que ficou no cabo virtual depois que os fones foram desligados, alguns segundos de som nos alto-falantes enquanto uma troca de codec reconecta, e som também em fones com fio (é assim que o loopback do sistema funciona).

### Constatações por trás da lista de verificação {#wireless-findings}

- **Segundo adaptador e conexão dupla**: um testador de longa data apontou esses dois fatores como as causas de conexões instáveis e de trocas de codec. As trocas de codec ficaram muito mais suaves depois que o aplicativo complementar foi desconectado.
- Um par de fones recusou uma primeira conexão enquanto ainda estava conectado a um celular com o LE Audio ativado.
- Um receptor de mouse gamer ao lado do adaptador, em um PC sem adaptador Wi-Fi para orientar o AFH, limitou o link a cerca de 750 kbps. O adaptador marcou como ruins até 46 dos 79 canais. Nesse link, qualquer taxa acima de 500 kbps sofria cortes, enquanto o ABR não perdeu nenhum pacote.
- Fones intra-auriculares a um metro do adaptador ainda tinham sinal fraco, o suficiente para uma interrupção a cada poucos minutos perto do limite da taxa de bits.
- O SBC XQ acima do bitpool 36 ficou em silêncio em fones intra-auriculares baratos cuja capacidade SBC permitia 53. Nesses mesmos fones, o LHDC V5 tinha interrupções aleatórias, enquanto o LDAC se mantinha estável.
- Um link limpo aguenta uma taxa de bits alta: o adaptador integrado de um notebook transmitiu LDAC a 990 kbps por 5 minutos sem perder nenhum pacote.
