# syno — roadmap

O que já existe, o que vem depois e o que ainda precisa ser decidido.
Criado em 23/12/2026.

O protocolo prevê 43 recursos e **15 funcionam**: pareamento, texto e imagens copiados, envio de arquivos, estado do telefone, notificações (ver, usar as ações e responder), controles de mídia, achar o telefone, silêncio e lanterna, linha do tempo, arquivos do telefone, lista de apps e prateleira. Os outros 28 estão distribuídos nas etapas abaixo. A ordem é uma proposta e pode mudar.

Esforço: **P** pequeno, **M** médio, **G** grande. É uma comparação entre os itens, não um prazo.

---

## Pronto

- [x] Pareamento por código de 6 dígitos ou QR
- [x] Conexão só na rede local, criptografada, que volta sozinha
- [x] Texto copiado, nos dois sentidos
- [x] Painel do desktop com bateria, armazenamento, memória, temperatura e Wi-Fi
- [x] Ver no PC o que está conectado ao telefone, por Bluetooth, USB ou fone com fio
- [x] Envio de arquivos nos dois sentidos
- [x] Retomada automática de envios interrompidos (até 5 minutos)
- [x] Ícone novo, na identidade do Akoue e do Hodie
- [x] Tema claro, e cores, fontes e botões no padrão do merum
- [x] Trocar de aparelho no PC com um clique, em qualquer aba

---

## Etapa 1 — Fechar a base

Para usar o syno todo dia sem o `tauri dev`.

- [x] **P** Juntar `icone-novo` no `main`
- [x] **P** Gerar e instalar o `.deb`, conferindo o ícone na dock e na bandeja do Pop!_OS
- [x] **P** Abrir junto com o computador
- [x] **P** Trocar o destaque verde pelo laranja da suite, no desktop e no Android
- [x] **P** Criar os arquivos de licença e o `CONTRIBUTING.md`

**Pronta quando:** o syno abre pelo menu, com o ícone certo, e conecta sozinho depois de reiniciar o PC.

## Etapa 2 — Avisos e controle rápido

Preenche os espaços "em breve" da tela inicial. Notificações e mídia usam a mesma permissão do Android, então vale fazer as duas juntas.

- [x] **M** Notificações do telefone no PC, com escolha de quais apps aparecem
- [x] **P** Dispensar, usar as ações e responder pelo PC
- [x] **M** Controles de mídia: o que está tocando, pausar, avançar, volume
- [x] **P** Tocar o telefone para achá-lo
- [x] **P** Silêncio e lanterna
- [x] **P** Abrir o syno sozinho quando o telefone liga ou o app é atualizado
- [x] **P** Linha do tempo que não se perde ao fechar o app

**Limite do Android:** um app comum não pode ligar ou desligar Wi-Fi, Bluetooth e hotspot nas versões recentes. Por isso esses três botões saíram do painel.

**Pronta quando:** dá para ler e responder uma mensagem e pausar a música sem pegar o telefone.

## Etapa 3 — Arquivos e clipboard completos

- [x] **M** Aba "arquivos": navegar pelas pastas do telefone, baixar e enviar
- [x] **P** Criar pastas no telefone pelo PC
- [x] **M** Enviar pastas inteiras do PC para o telefone
- [x] **P** Aba "apps": ver os apps instalados (abrir pelo PC fica na etapa 5)
- [x] **P** Imagens copiadas
- [ ] **M** Histórico do clipboard, criptografado e sem senhas
- [ ] **M** Arquivos do PC no telefone, só nas pastas liberadas
- [x] **P** Prateleira: um lugar para deixar itens e pegar depois
- [ ] **G** Pastas sincronizadas, para aposentar o Syncthing (requisitos abaixo)

**O que as pastas sincronizadas precisam ter:**
- Escolher os pares de pastas e o sentido: só do telefone para o PC, só do PC para o telefone, ou os dois.
- Funcionar sozinhas em segundo plano e recuperar o atraso quando os aparelhos se reencontram.
- Nunca perder arquivo: se os dois lados mudarem o mesmo, ficam as duas versões. O que for apagado vai para uma lixeira.
- Cobrir o que o Syncthing faz hoje, a começar pelo backup automático do Hodie.
- Rodar ao lado do Syncthing, em pastas de teste, antes de substituí-lo.

Começa pelo sentido único, que já atende ao backup do Hodie. Os dois sentidos vêm depois.

**Onde está (26/12/2026):** do telefone para o PC funciona no Redmi, com mudança, exclusão, conflito e retomada depois de queda. Falta o backup do Hodie e uns dias ao lado do Syncthing.

**Pronta quando:** dá para achar uma foto no telefone e trazê-la para o PC sem cabo e sem tocar no aparelho, e o Syncthing pode ser desinstalado.

## Depois da etapa 3 — Fila de músicas

Pedido em 23/12/2026. O telefone de música é o Redmi, com o Akoue.

- [ ] **M** Ver no PC as próximas músicas, junto do controle de mídia
- [ ] **P** Tocar uma música da fila com um clique

**O que já se sabe:** o Akoue publica a fila inteira na sessão de mídia do Android, diz qual item está tocando e aceita pular para outro. O syno já lê essa sessão, então o Akoue não deve precisar mudar. Falta o syno ler a fila e mandar ao PC só um trecho (a atual e as próximas), porque ela pode ter milhares de músicas.

**Cuidados:** a mensagem nova não pode derrubar a conexão com uma versão antiga do syno. Outros players só mostram a fila se também a publicarem. O Redmi precisa estar com o acesso a notificações ligado.

**Pronta quando:** dá para ver e escolher a próxima música do Redmi sem sair do PC.

## Etapa 4 — Telefone como controle do PC

- [ ] **M** Touchpad e teclado
- [ ] **P** Controle de apresentação
- [ ] **P** Bloquear e suspender o PC
- [ ] **M** Ligar o PC pela rede (depende da placa de rede e da BIOS)
- [ ] **M** Painel de botões e paleta de comandos
- [ ] **M** Mouse por movimento e ditado por voz

**Investigar antes:** no Wayland, um app não move o mouse nem digita livremente. É preciso testar o que o COSMIC permite.

**Pronta quando:** dá para usar o PC do sofá.

## Etapa 5 — Tela e apps

A parte mais difícil do projeto.

- [ ] **G** Espelhar a tela do telefone, com vídeo fluido
- [ ] **G** Tocar e digitar na tela espelhada
- [ ] **P** Gravar a tela
- [ ] **G** Abrir apps do telefone em janelas no PC

**Limite do Android:** só ver a tela exige confirmar no aparelho a cada sessão. Tocar, digitar, gravar e abrir apps vai usar ADB (depuração USB ou Wi-Fi), como recurso opcional: sem ele, o resto do syno continua funcionando.

**Pronta quando:** dá para usar um app do telefone pelo PC sem atraso que incomode.

## Etapa 6 — Som e câmera

- [ ] **M** Áudio do PC no telefone e telefone como caixa de som
- [ ] **G** Telefone como microfone
- [ ] **G** Telefone como webcam
- [ ] **M** Tirar foto e digitalizar documento direto para o PC

**Investigar antes:** para aparecer em chamadas de vídeo, o telefone precisa virar uma câmera e um microfone virtuais no Linux. A câmera costuma exigir um módulo extra no sistema.

## Etapa 7 — Chamadas e mensagens

- [ ] **M** Aviso de chamada no PC, atender e recusar
- [ ] **P** Histórico de chamadas
- [ ] **M** Ler e enviar SMS
- [ ] **G** MMS

**Limite:** WhatsApp, Telegram e Signal não abrem as conversas para outros apps. No syno, eles funcionam pelas notificações da etapa 2: ler o que chega e responder. O README promete uma caixa única com todos e precisa ser corrigido.

## Etapa 8 — Abrir para outras pessoas

O syno será open source e disponível para qualquer pessoa. Por enquanto é de uso pessoal, então esta etapa fica por último.

- [ ] **M** Guardar as chaves no cofre do sistema (hoje ficam num arquivo sem criptografia, que só o seu usuário lê)
- [ ] **P** Assinar o APK e as atualizações (a chave do atualizador está vazia)
- [ ] **M** Gerar e testar as versões automaticamente no GitHub
- [ ] **M** Diagnóstico de conexão: explicar por que os aparelhos não se acham
- [ ] **P** Revisar o código e o histórico do git antes de tornar o repositório público (hoje é privado)
- [ ] **G** Testar no Windows e no macOS

---

## Decisões tomadas (23/12/2026)

1. **Cor de destaque:** laranja, como no Akoue e no Hodie.
2. **Público:** uso pessoal por enquanto; depois, open source e disponível para qualquer um.
3. **Pastas sincronizadas:** entram, para substituir o Syncthing.
4. **ADB:** aceito para a etapa 5, como opcional.

## Em toda etapa

- Os testes automáticos passam e o recurso é testado no telefone real.
- Cada recurso pode ser ligado e desligado por aparelho.
- Permissões novas no Android só são pedidas quando o recurso é ligado.
- Este arquivo e o README são atualizados.
