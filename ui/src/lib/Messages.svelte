<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { invoke, openUrl, type Embed, type Message, type Picked } from './api'
  import { bot, guild } from './bot.svelte'
  import Icon from './Icon.svelte'
  import { byCategory, fileSize, linkify, MAX_MESSAGES } from './rules'
  import { record, saved } from './saved.svelte'
  import { attempt, confirm, toast } from './ui.svelte'

  const MAX_TEXT = 2000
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
  let files = $state<Picked[]>([])
  let busy = $state(false)
  let loading = $state(false)
  let problem = $state('')
  let list = $state<HTMLElement>()
  let box = $state<HTMLTextAreaElement>()

  const g = $derived(guild()!)
  const groups = $derived(byCategory(g.channels.filter((c) => !c.missing.includes('View Channels'))))
  const channel = $derived(g.channels.find((c) => c.id === saved.textChannel[g.id]) ?? g.channels.find((c) => !c.voice && !c.missing.includes('View Channels')))
  const canSend = $derived(channel && !channel.missing.includes('Send Messages'))
  const length = $derived([...text].length)
  const empty = $derived(!text.trim() && !files.length && !(embedOn && (embed.title.trim() || embed.description.trim() || embed.image.trim())))

  onMount(() => {
    invoke<Picked[]>('files_list').then((f) => (files = f)).catch((e) => toast(String(e), false))
    return () => {
      bot.channel = ''
      bot.messages = []
      // fails only when the bot is already off, which closes the channel too
      invoke('bot_open', { channel: null }).catch(() => {})
    }
  })

  const id = $derived(channel?.id)
  $effect(() => { if (id) void open(id) })

  async function open(target: string) {
    bot.channel = target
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
    const ok = editing
      ? await attempt('Editing', () => invoke('bot_edit', { channel: target.id, message: editing!.id, content: text }))
      : await attempt('Sending', () =>
          invoke('bot_send', {
            channel: target.id,
            draft: {
              content: text,
              embed: embedOn ? { ...embed, color: parseInt(color.slice(1), 16) } : null,
              reply_to: replyTo?.id ?? null,
              ping_everyone: pingAll,
            },
          }),
        )
    if (ok) {
      record(`${editing ? 'Edited a message' : 'Sent a message'} in ${target.name}`)
      reset()
    }
    busy = false
    await tick()
    box?.focus()
  }

  function reset() {
    if (!editing) {
      files = []
      embed = noEmbed()
      embedOn = false
      pingAll = false
    }
    text = ''
    replyTo = editing = null
  }

  function onKey(e: KeyboardEvent) {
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
    if (!(await confirm({ title: 'Delete this message?', body: m.text.slice(0, 200) || 'It will be gone for everyone.', yes: 'Delete', danger: true }))) return
    const ok = await attempt('Deleting', () => invoke('bot_delete', { channel: m.channel, message: m.id }))
    if (ok) record(`Deleted a message in ${channel?.name}`)
  }
  const attach = () => attempt('Attaching', async () => (files = await invoke<Picked[]>('files_pick')))
  const detach = (index: number) => attempt('Removing the file', async () => (files = await invoke<Picked[]>('files_drop', { index })))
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

{#snippet rich(t: string)}
  {#each linkify(t) as part}{#if part.url}<button class="lnk" onclick={() => open_(part.text)}>{part.text}</button>{:else}{part.text}{/if}{/each}
{/snippet}

<div class="split">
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
        <p class="blank">The bot can't see any channels here.</p>
      {:else}
        {#each bot.messages as m (m.id)}
          <article class:target={m.id === replyTo?.id || m.id === editing?.id}>
            <img class="face" src={m.avatar} alt="" loading="lazy" />
            <div class="body">
              {#if m.reply}<p class="re"><Icon name="reply" size={12} /> <b>{m.reply.author}</b> {m.reply.text}</p>{/if}
              <p class="by"><b>{m.author}</b>{#if m.bot}<span>Bot</span>{/if}<time datetime={m.time}>{time(m.time)}</time>{#if m.edited}<span>edited</span>{/if}</p>
              {#if m.text}<p class="txt">{@render rich(m.text)}</p>{/if}
              {#each m.embeds as e}
                <div class="emb" style="border-left-color:{hex(e.color)}">
                  {#if e.title}<b>{e.title}</b>{/if}
                  {#if e.description}<p class="txt">{@render rich(e.description)}</p>{/if}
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
          <textarea class="field" rows="3" placeholder="Description" aria-label="Embed description" maxlength="4096" bind:value={embed.description}></textarea>
          <input class="field" placeholder="Link (https://…)" aria-label="Embed link" bind:value={embed.url} />
          <input class="field" placeholder="Image address (https://…)" aria-label="Embed image address" bind:value={embed.image} />
          <div class="row">
            <input class="field" placeholder="Footer" aria-label="Embed footer" maxlength="2048" bind:value={embed.footer} />
            <input type="color" aria-label="Embed colour" bind:value={color} />
          </div>
        </fieldset>
      {/if}
      {#if files.length && !editing}
        <ul class="files">
          {#each files as f, i}
            <li>{f.name} <span class="muted">{fileSize(f.size)}</span><button type="button" class="btn square" aria-label="Remove {f.name}" onclick={() => detach(i)}><Icon name="close" size={14} /></button></li>
          {/each}
        </ul>
      {/if}
      <textarea class="field" rows="2" aria-label="Message" placeholder={canSend ? `Message ${channel?.name}` : 'The bot may not send messages here'} disabled={!canSend} bind:this={box} bind:value={text} onkeydown={onKey}></textarea>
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
  .split { display: grid; grid-template-columns: 200px minmax(0, 1fr); gap: 12px; height: 100%; min-height: 0; }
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
  .txt { font-size: 14px; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
  .lnk { display: inline; padding: 0; border: 0; background: none; color: var(--accent); text-align: left; overflow-wrap: anywhere; }
  .lnk:hover { text-decoration: underline; }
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
