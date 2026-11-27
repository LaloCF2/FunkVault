<script>
  import { fly } from "svelte/transition";

  let { onRequest, onRetry, busy = false, error = "" } = $props();
</script>

<section class="wrap">
  <div class="icon rise" style="--d:100ms">
    <svg viewBox="0 0 24 24" width="46" height="46" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
      <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
      <path d="M12 11v4M10 13h4" />
    </svg>
  </div>

  <h1 class="rise" style="--d:180ms">Necesito acceso a tus archivos</h1>

  <p class="rise" style="--d:250ms">
    Para encontrar tus motores (<b>.PsychEngine</b>, <b>.PSlice</b>, <b>.NovaFlare</b>,
    <b>.CodenameEngine</b>…) y ordenar sus mods, activa <b>“Permitir acceso para administrar todos los archivos”</b>.
  </p>

  <ol class="rise" style="--d:320ms">
    <li>Toca <b>Dar permiso</b>.</li>
    <li>Activa el interruptor de <b>FunkVault</b>.</li>
    <li>Regresa a la app, se actualiza sola.</li>
  </ol>

  {#if error}
    <div class="error" transition:fly={{ y: 10, duration: 250 }}>{error}</div>
  {/if}

  <div class="actions rise" style="--d:400ms">
    <button class="primary" onclick={onRequest} disabled={busy}>
      {busy ? "Abriendo…" : "Dar permiso"}
    </button>
    <button class="ghost" onclick={onRetry}>Ya lo activé</button>
  </div>
</section>

<style>
  .wrap {
    min-height: 100vh;
    padding: calc(var(--top) + 30px) 28px calc(var(--bottom) + 24px);
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 18px;
  }

  .icon {
    width: 88px;
    height: 88px;
    border-radius: 26px;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, var(--accent), var(--accent-2));
    box-shadow: 0 18px 50px rgba(167, 139, 250, 0.4);
    animation: float 4s ease-in-out infinite;
  }

  @keyframes float {
    50% {
      transform: translateY(-8px);
    }
  }

  h1 {
    margin: 8px 0 0;
    font-size: 1.7rem;
    line-height: 1.2;
  }

  p,
  ol {
    margin: 0;
    color: var(--muted);
    line-height: 1.55;
  }

  b {
    color: var(--text);
    font-weight: 600;
  }

  ol {
    padding-left: 20px;
  }

  .error {
    background: rgba(248, 113, 113, 0.12);
    border: 1px solid rgba(248, 113, 113, 0.35);
    color: #fecaca;
    padding: 12px 14px;
    border-radius: 14px;
    font-size: 0.9rem;
  }

  .actions {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-top: 10px;
  }

  .primary {
    padding: 16px;
    border-radius: 16px;
    font-weight: 700;
    font-size: 1.05rem;
    background: linear-gradient(135deg, var(--accent), var(--accent-2));
    box-shadow: 0 10px 30px rgba(244, 114, 182, 0.3);
  }

  .primary:disabled {
    opacity: 0.6;
  }

  .ghost {
    padding: 14px;
    border-radius: 16px;
    background: var(--card);
    border: 1px solid var(--line);
    color: var(--muted);
  }
</style>
