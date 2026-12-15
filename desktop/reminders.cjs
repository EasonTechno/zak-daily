'use strict';

// The renderer owns the task list and restores future reminders at launch.
// Keep one timer in the main process so hidden windows are never responsible
// for waking the app. Recheck the wall clock on resume and at least every minute.
function createReminders(notify) {
  let queue = [];
  let timer;
  function deliver(now) {
    const due = [];
    while (queue.length && queue.at(-1).at <= now) due.push(queue.pop());
    // A large imported list or a long sleep should not flood the OS.
    if (due.length > 5) {
      notify({ id: due[0].id, title: due[0].title + ' 等 ' + due.length + ' 项待办已到时间' });
    } else {
      due.forEach(notify);
    }
  }
  function check() {
    clearTimeout(timer);
    const now = Date.now();
    deliver(now);
    if (queue.length) timer = setTimeout(check, Math.min(queue.at(-1).at - now, 60_000));
  }

  function replace(items) {
    if (!Array.isArray(items) || items.length > 50_000) return false;
    const byId = new Map();
    const now = Date.now();
    for (const item of items) {
      const { id, title, at } = item || {};
      if (typeof id !== 'string' || !/^[a-zA-Z0-9_-]{1,80}$/.test(id) ||
          typeof title !== 'string' || title.length > 150 || !title.trim() ||
          !Number.isSafeInteger(at) || at > 8.64e15) return false;
      byId.set(id, { id, title, at });
    }
    // A routine refresh might race the timer on the minute boundary.
    // Deliver previously armed reminders due now before replacing them.
    // The renderer includes recently due tasks. Keep those only if they
    // were armed earlier, and discard deleted, rescheduled or completed ones.
    queue = queue.filter(old => old.at <= now && byId.get(old.id)?.at === old.at);
    deliver(now);
    queue = [...byId.values()].filter(item => item.at > now).sort((a, b) => b.at - a.at);
    check();
    return true;
  }
  return { check, replace };
}

module.exports = { createReminders };
