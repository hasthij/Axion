<script lang="ts">
  import { listen } from '@tauri-apps/api/event'
  import { onMount, tick, untrack } from 'svelte'
  import { invoke, openUrl, type Embed, type Message, type Picked } from './api'
  import { bot, guild } from './bot.svelte'
  import FormatBar, { formatKey } from './FormatBar.svelte'
  import Icon from './Icon.svelte'
  import { plain } from './markdown'
  import Markdown from './Markdown.svelte'
  import { byCategory, fileSize, isPicture, MAX_MESSAGES } from './rules'
  import { record, saved } from './saved.svelte'
  import Thumb from './Thumb.svelte'
  import { attempt, confirm, toast } from './ui.svelte'

  const MAX_TEXT = 2000
  const MAX_FILE = 10 * 1024 * 1024
  const NEAR_BOTTOM = 80
  const DEFAULT_COLOR = '#60cdff'
  const noEmbed = (): Embed => ({ title: '', description: '', url: '', image: '', footer: '', color: null })

  let text = $state('')
  let embedOn = $state(false)
  let embed = $state(noEmbed())
  let color = $state(DEFAULT_COLOR)
  let pingAll = $state(false)
  let replyTo = $state<Message | null>(null)
  let editing = $state<Message | null>(null)
  let busy = $state(false)
  let loading = $state(false)
  let problem = $state('')
  let list = $state<HTMLElement>()
  let box = $state<HTMLTextAreaElement>()
  let about = $state<HTMLTextAreaElement>() // the embed's description
  let inAbout = $state(false) // which of the two the formatting works on
  let dragging = $state(false)

  const g = $derived(guild()!)
  const visible = $derived(g.channels.filter((c) => !c.missing.includes('View Channels')))
  const groups = $derived(byCategory(visible))
  const channel = $derived(visible.find((c) => c.id === saved.textChannel[g.id]))
  const canSend = $derived(channel && !channel.missing.includes('Send Messages'))
  const length = $derived([...text].length)
  const empty = $derived(!text.trim() && !bot.files.length && !(embedOn && (embed.title.trim() || embed.description.trim() || embed.image.trim())))

  onMount(() => {
    void listFiles()
    const un = listen<'enter' | 'drop' | 'leave'>('drag', (e) => {
      dragging = e.payload === 'enter'
      if (e.payload === 'drop') void takeDrop()
    })
    un.catch((e) => toast(String(e), false))
    return () => {
      un.then((stop) => stop(), () => {})
      // on a server switch the next tab may have opened its channel already
      if (bot.channel !== opened) return
      bot.channel = ''
      bot.messages = []
      void tick().then(() => {
        // fails only when the bot is already off, which closes the channel too
        if (!bot.channel) invoke('bot_open', { channel: null }).catch(() => {})
      })
    }
  })

  let opened = ''
  const id = $derived(channel?.id)
  $effect(() => {
    if (id) return void open(id)
    loading = false
    problem = ''
    // start somewhere, but never move a message being written to a channel that wasn't picked
    const first = visible.find((c) => !c.voice)
    if (!opened && first) saved.textChannel[g.id] = first.id
  })

  async function open(target: string) {
    bot.channel = opened = target
    bot.messages = []
    // an edit belongs to the channel it was started in; a new message can be carried over
    if (untrack(() => editing)) text = ''
    replyTo = editing = null
    problem = ''
    loading = true
    try {
      const found = await invoke<Message[]>('bot_open', { channel: target })
      if (bot.channel === target) bot.messages = found
    } catch (e) {
      if (bot.channel === target) problem = String(e)
    } finally {
      if (bot.channel === target) loading = false
    }
    await tick()
    list?.scrollTo({ top: list.scrollHeight })
  }

  // follow new messages, unless the user has scrolled up to read
  let stick = true
  $effect(() => {
    void bot.messages.length
    if (stick) tick().then(() => list?.scrollTo({ top: list.scrollHeight }))
  })

  async function send() {
    if (!channel || empty || busy || length > MAX_TEXT) return
    busy = true
    const target = channel
    const place = `${target.name}, ${g.name}`
    // all of this can change before the message is out
    const edit = editing
    const sent = { text, reply: replyTo?.id }
    const ok = edit
      ? await attempt('Editing', () => invoke('bot_edit', { channel: target.id, message: edit.id, content: text }))
      : await attempt('Sending', () =>
          invoke('bot_send', {
            channel: target.id,
            attached: bot.files.map((f) => f.id),
            draft: {
              content: text,
              embed: embedOn ? { ...embed, color: parseInt(color.slice(1), 16) } : null,
              reply_to: replyTo?.id ?? null,
              ping_everyone: pingAll,
            },
          }),
        )
    if (!edit) await listFiles()
    if (ok) {
      record(`${edit ? 'Edited a message' : 'Sent a message'} in ${place}`)
      reset(edit, sent)
    }
    busy = false
    await tick()
    box?.focus()
  }

  const listFiles = () => attempt('Listing the files', async () => (bot.files = await invoke<Picked[]>('files_list')))

  /** Clears what went out, and keeps what was started since. */
  function reset(edit: Message | null, sent: { text: string; reply?: string }) {
    if (!edit) {
      embed = noEmbed()
      embedOn = false
      pingAll = false
      if (replyTo?.id === sent.reply) replyTo = null
    }
    if (editing?.id !== edit?.id) return
    if (text === sent.text || edit) text = ''
    editing = null
  }

  function onKey(e: KeyboardEvent & { currentTarget: HTMLTextAreaElement }) {
    if (formatKey(e)) return
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault()
      void send()
    } else if (e.key === 'Escape' && (editing || replyTo)) {
      if (editing) text = ''
      editing = replyTo = null
    }
  }

  function startEdit(m: Message) {
    editing = m
    replyTo = null
    text = m.raw
    box?.focus()
  }
  async function remove(m: Message) {
    if (!(await confirm({ title: 'Delete this message?', body: plain(m.text).slice(0, 200) || 'It will be gone for everyone.', yes: 'Delete', danger: true }))) return
    const ok = await attempt('Deleting', () => invoke('bot_delete', { channel: m.channel, message: m.id }))
    if (ok) record(`Deleted a message in ${channel?.name}`)
  }
  const attach = () => attempt('Attaching', async () => (bot.files = await invoke<Picked[]>('files_pick')))
  const detach = (id: number) => attempt('Removing the file', async () => (bot.files = await invoke<Picked[]>('files_remove', { id })))
  async function takeDrop() {
    if (!canSend || editing) return toast(editing ? 'Finish your edit first, then drop the files.' : 'The bot may not send files here.', false)
    await attempt('Attaching', async () => (bot.files = await invoke<Picked[]>('files_take_drop')))
    box?.focus()
  }
  function onPaste(e: ClipboardEvent) {
    const data = e.clipboardData
    // text copied from a document can carry a picture of itself along
    if (editing || !data?.files.length || data.types.includes('text/plain')) return
    e.preventDefault()
    void pasteFiles([...data.files])
  }
  const pasteFiles = (list: File[]) => attempt('Pasting', async () => {
    const server = saved.guild
    for (const f of list) {
      if (f.size > MAX_FILE) throw `${f.name} is bigger than 10 MB.`
      const bytes = new Uint8Array(await f.arrayBuffer())
      if (saved.guild !== server) return
      bot.files = await invoke<Picked[]>('files_paste', bytes, { headers: { name: encodeURIComponent(f.name) } })
    }
  })
  const open_ = (url: string) => attempt('Opening the link', () => openUrl(url))

  function saveTemplate() {
    const t = text.trim()
    if (!t || saved.templates.includes(t)) return
    saved.templates.push(t)
    toast('Template saved')
  }
  const time = (iso: string) => new Date(iso).toLocaleString([], { dateStyle: 'short', timeStyle: 'short' })
  const hex = (n: number | null) => (n === null ? 'var(--surface-2)' : `#${n.toString(16).padStart(6, '0')}`)
</script>

<div class="split">
  {#if dragging}
    <div class="drop" class:no={!canSend || editing}>
      <Icon name="attach" size={32} />
      <b>{editing ? 'Finish your edit first' : canSend ? `Drop to attach to ${channel?.name}` : 'The bot may not send files here'}</b>
      <span>{g.name}</span>
    </div>
  {/if}
  <nav aria-label="Channels">
    {#each groups as cat (cat.name)}
      {#if cat.name}<h3>{cat.name}</h3>{/if}
      {#each cat.channels as c (c.id)}
        <button class="ch" class:on={c.id === id} aria-current={c.id === id ? 'true' : undefined} onclick={() => (saved.textChannel[g.id] = c.id)}>
          <span aria-hidden="true">{#if c.voice}<Icon name="voice" size={14} />{:else}#{/if}</span>{c.name}
        </button>
      {/each}
    {/each}
  </nav>

  <div class="chat">
    <select class="field narrow" aria-label="Channel" value={id} onchange={(e) => (saved.textChannel[g.id] = e.currentTarget.value)}>
      {#each groups as cat (cat.name)}
        <optgroup label={cat.name || 'Channels'}>{#each cat.channels as c (c.id)}<option value={c.id}>{c.name}</option>{/each}</optgroup>
      {/each}
    </select>

    {#if bot.profile && !bot.profile.can_read}
      <p class="card warn">Messages look empty because Message Content Intent is off. Turn it on for your bot in the Discord Developer Portal, then turn the bot off and on in Settings.</p>
    {/if}

    <div class="list" bind:this={list} onscroll={() => { if (list) stick = list.scrollHeight - list.scrollTop - list.clientHeight < NEAR_BOTTOM }} role="log" aria-label="Last {MAX_MESSAGES} messages">
      {#if loading}
        <p class="blank" role="status">Loading messages…</p>
      {:else if problem}
        <p class="blank err" role="alert">{problem}</p>
      {:else if !channel}
        <p class="blank">{visible.length ? 'Pick a channel to read and write in.' : "The bot can't see any channels here."}</p>
      {:else}
        {#each bot.messages as m (m.id)}
          <article class:target={m.id === replyTo?.id || m.id === editing?.id}>
            <img class="face" src={m.avatar} alt="" loading="lazy" />
            <div class="body">
              {#if m.reply}<p class="re"><Icon name="reply" size={12} /> <b>{m.reply.author}</b> {m.reply.text}</p>{/if}
              <p class="by"><b>{m.author}</b>{#if m.bot}<span>Bot</span>{/if}<time datetime={m.time}>{time(m.time)}</time>{#if m.edited}<span>edited</span>{/if}</p>
              {#if m.text}<Markdown text={m.text} />{/if}
              {#each m.embeds as e}
                <div class="emb" style="border-left-color:{hex(e.color)}">
                  {#if e.title}<b>{e.title}</b>{/if}
                  {#if e.description}<Markdown text={e.description} />{/if}
                  {#if e.image}<img src={e.image} alt="" loading="lazy" />{/if}
                  {#if e.footer}<small>{e.footer}</small>{/if}
                </div>
              {/each}
              {#each m.files as f (f.url)}
                {#if f.image}
                  <button class="pic" aria-label="Open {f.name}" onclick={() => open_(f.url)}><img src={f.url} alt={f.name} loading="lazy" /></button>
                {:else}
                  <button class="btn" onclick={() => open_(f.url)}><Icon name="attach" size={14} /> {f.name} <span class="muted">{fileSize(f.size)}</span></button>
                {/if}
              {/each}
            </div>
            <div class="acts">
              <button class="btn square" aria-label="Reply to {m.author}" title="Reply" onclick={() => { replyTo = m; if (editing) text = ''; editing = null; box?.focus() }}><Icon name="reply" size={15} /></button>
              {#if m.mine}
                <button class="btn square" aria-label="Edit message" title="Edit" onclick={() => startEdit(m)}><Icon name="edit" size={15} /></button>
                <button class="btn square danger" aria-label="Delete message" title="Delete" onclick={() => remove(m)}><Icon name="trash" size={15} /></button>
              {/if}
            </div>
          </article>
        {:else}
          <p class="blank">No messages here yet.</p>
        {/each}
      {/if}
    </div>

    <form class="card" onsubmit={(e) => { e.preventDefault(); void send() }}>
      {#if editing || replyTo}
        <div class="row ctx">
          <span>{editing ? 'Editing your message' : `Replying to ${replyTo?.author}`}</span>
          <button type="button" class="btn square" aria-label="Cancel" onclick={() => { if (editing) text = ''; editing = replyTo = null }}><Icon name="close" size={14} /></button>
        </div>
      {/if}
      {#if embedOn && !editing}
        <fieldset>
          <legend>Embed</legend>
          <input class="field" placeholder="Title" aria-label="Embed title" maxlength="256" bind:value={embed.title} />
          <textarea class="field" rows="3" placeholder="Description" aria-label="Embed description" maxlength="4096" bind:this={about} bind:value={embed.description} onfocus={() => (inAbout = true)} onkeydown={formatKey}></textarea>
          <input class="field" placeholder="Link (https://…)" aria-label="Embed link" bind:value={embed.url} />
          <input class="field" placeholder="Image address (https://…)" aria-label="Embed image address" bind:value={embed.image} />
          <div class="row">
            <input class="field" placeholder="Footer" aria-label="Embed footer" maxlength="2048" bind:value={embed.footer} />
            <input type="color" aria-label="Embed colour" bind:value={color} />
          </div>
        </fieldset>
      {/if}
      {#if bot.files.length && !editing}
        <ul class="files">
          {#each bot.files as f (f.id)}
            <li>{#if isPicture(f.name)}<Thumb id={f.id} />{/if}{f.name} <span class="muted">{fileSize(f.size)}</span><button type="button" class="btn square" aria-label="Remove {f.name}" disabled={busy} onclick={() => detach(f.id)}><Icon name="close" size={14} /></button></li>
          {/each}
        </ul>
      {/if}
      <FormatBar box={inAbout && about ? about : box} disabled={!canSend} />
      <textarea class="field" rows="2" aria-label="Message" placeholder={canSend ? `Message ${channel?.name} in ${g.name}` : channel ? 'The bot may not send messages here' : 'Pick a channel first'} disabled={!canSend} bind:this={box} bind:value={text} onfocus={() => (inAbout = false)} onkeydown={onKey} onpaste={onPaste}></textarea>
      <div class="tools">
        {#if !editing}
          <button type="button" class="btn square" aria-label="Attach files" title="Attach files" disabled={!canSend} onclick={attach}><Icon name="attach" size={16} /></button>
          <button type="button" class="btn" aria-pressed={embedOn} class:lit={embedOn} disabled={!canSend} onclick={() => (embedOn = !embedOn)}>Embed</button>
          <label class="chk"><input type="checkbox" bind:checked={pingAll} /> Allow @everyone</label>
        {/if}
        {#if saved.templates.length}
          <select class="field tpl" aria-label="Use a template" value="" onchange={(e) => { const i = e.currentTarget.value; e.currentTarget.value = ''; if (i) { text = saved.templates[Number(i)]; box?.focus() } }}>
            <option value="" hidden>Templates</option>
            {#each saved.templates as t, i}<option value={i}>{t.slice(0, 60)}</option>{/each}
          </select>
        {/if}
        <button type="button" class="btn" disabled={!text.trim()} onclick={saveTemplate}>Save as template</button>
        <span class="muted cnt" class:bad={length > MAX_TEXT}>{length} / {MAX_TEXT}</span>
        <button class="btn primary" disabled={!canSend || empty || busy || length > MAX_TEXT}><Icon name="send" size={15} /> {busy ? 'Sending…' : editing ? 'Save' : 'Send'}</button>
      </div>
    </form>
  </div>
</div>

<style>
  .drop { position: absolute; inset: 0; z-index: 3; display: grid; place-content: center; justify-items: center; gap: 6px; padding: 16px; text-align: center; pointer-events: none; color: var(--accent); background: color-mix(in srgb, var(--bg) 88%, transparent); border: 2px dashed var(--accent); border-radius: var(--radius); }
  .drop.no { color: var(--err); border-color: var(--err); }
  .drop b { font-size: 18px; color: var(--text); overflow-wrap: anywhere; }
  .drop span { color: var(--muted); font-size: 14px; }
  .split { position: relative; display: grid; grid-template-columns: 200px minmax(0, 1fr); gap: 12px; height: 100%; min-height: 0; }
  nav { overflow-y: auto; padding-right: 4px; }
  h3 { margin: 12px 8px 4px; font-size: 12px; color: var(--muted); }
  .ch { display: flex; align-items: center; gap: 8px; width: 100%; min-height: 32px; padding: 4px 8px; border: 0; background: transparent; color: var(--muted); font-size: 13px; text-align: left; border-radius: var(--radius); overflow-wrap: anywhere; transition: color var(--ease), background var(--ease); }
  .ch span { width: 14px; flex: none; }
  .ch:hover { color: var(--text); background: var(--surface); }
  .ch.on { color: var(--text); background: var(--surface-2); }
  .narrow { display: none; }
  .chat { display: flex; flex-direction: column; gap: 10px; min-height: 0; }
  .warn { margin: 0; font-size: 13px; border-color: var(--accent); }
  .list { flex: 1; min-height: 120px; overflow-y: auto; display: flex; flex-direction: column; }
  .list > article:first-child { margin-top: auto; }
  article { display: flex; gap: 10px; padding: 8px; position: relative; }
  article:hover, article.target { background: var(--surface); }
  .body { flex: 1; min-width: 0; display: grid; gap: 4px; justify-items: start; }
  .body p { margin: 0; }
  .by { display: flex; flex-wrap: wrap; align-items: baseline; gap: 8px; font-size: 12px; color: var(--muted); }
  .by b { font-size: 14px; font-weight: 600; color: var(--text); }
  .re { font-size: 12px; color: var(--muted); max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .re :global(svg) { display: inline; vertical-align: -2px; }
  .emb { display: grid; gap: 4px; padding: 8px 12px; border-left: 3px solid; background: var(--surface); font-size: 14px; max-width: 440px; }
  .emb img, .pic img { display: block; max-width: 100%; max-height: 220px; }
  .emb small { color: var(--muted); }
  .pic { padding: 0; border: 1px solid var(--surface-2); background: none; max-width: 100%; }
  .acts { display: flex; gap: 4px; position: absolute; top: 4px; right: 4px; opacity: 0; background: var(--surface); transition: opacity var(--ease); }
  article:hover .acts, .acts:focus-within { opacity: 1; }
  form { display: grid; gap: 8px; }
  textarea { resize: vertical; max-height: 200px; }
  .ctx { font-size: 13px; color: var(--accent); }
  fieldset { display: grid; gap: 6px; margin: 0; padding: 10px; border: 1px solid var(--surface-2); }
  legend { font-size: 12px; color: var(--muted); }
  input[type='color'] { width: 44px; height: 38px; flex: none; padding: 2px; border: 1px solid var(--surface-2); background: none; cursor: pointer; }
  .files { display: flex; flex-wrap: wrap; gap: 6px; list-style: none; margin: 0; padding: 0; font-size: 13px; }
  .files li { display: flex; align-items: center; gap: 6px; padding-left: 8px; border: 1px solid var(--surface-2); overflow-wrap: anywhere; }
  .files .btn { border: 0; }
  .tools { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .lit { border-color: var(--accent); color: var(--accent); }
  .chk { display: flex; align-items: center; gap: 6px; font-size: 13px; color: var(--muted); cursor: pointer; }
  .tpl { width: 120px; min-height: 34px; padding: 4px 8px; font-size: 13px; }
  .cnt { margin-left: auto; font-size: 12px; font-variant-numeric: tabular-nums; }
  .bad { color: var(--err); }
  @media (max-width: 760px) {
    .split { grid-template-columns: minmax(0, 1fr); }
    nav { display: none; }
    .narrow { display: block; }
  }
  @media (hover: none) { .acts { opacity: 1; } }
</style>
