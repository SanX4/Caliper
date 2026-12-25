<script lang="ts">
  // What can be done with a task, on a phone. Here once for all of them.
  import { untrack } from 'svelte';
  import { app } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import { taskMenu } from '../lib/taskMenu';
  import DatePicker from './DatePicker.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';

  let menu: Menu;
  let day: Menu;
  const asked = $derived(app.asking);
  /** A command goes for all selected tasks when this is one of them. */
  const several = $derived(asked && app.selected.has(asked.task.id) ? app.targets : asked ? [asked.task] : []);
  const items = $derived.by((): MenuItem[] => (asked ? [{ heading: asked.task.title }, ...taskMenu(asked.task, several)] : []));

  $effect(() => {
    if (asked) untrack(() => (asked.what === 'menu' ? menu : day).openAt(0, 0));
  });
</script>

<Menu bind:this={menu} {items} label={t('task.more')} />
<Menu bind:this={day} label={t('task.due')}>
  {#snippet content(close)}
    <DatePicker
      value={asked?.task.due}
      onpick={(due) => {
        close();
        void app.run('update_tasks', { tasks: several.map(({ id }) => ({ id, due })) });
      }}
    />
  {/snippet}
</Menu>
