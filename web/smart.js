/* Offline capture and scheduling. Neither operation mutates the user's tasks. */
(function (root) {
  'use strict';
  const commonJS = typeof module !== 'undefined' && module.exports;
  const D = commonJS ? require('./model.js') : root.Daily;
  const clock = minutes => D.pad(Math.floor(minutes / 60)) + ':' + D.pad(minutes % 60);
  const minutes = s => /^([01]?\d|2[0-3]):[0-5]\d$/.test(s) ? Number(s.split(':')[0]) * 60 + Number(s.slice(-2)) : null;
  const clip = (text, n) => text.trim().slice(0, n).replace(/[\uD800-\uDBFF]$/, '');
  const digit = '[零〇一二两三四五六七八九十]';
  const num = '(?:\\d{1,2}|' + digit + '{1,3})';
  function number(s) {
    if (/^\d+$/.test(s)) return Number(s);
    const value = s.replace(/〇/g,'零').replace(/两/g,'二').replace(/[零一二三四五六七八九]/g, c => '零一二三四五六七八九'.indexOf(c));
    if (!value.includes('十')) return Number(value);
    const [tens, ones] = value.split('十');
    return Number(tens || 1) * 10 + Number(ones || 0);
  }
  const calendarDate = new RegExp('(?:(\\d{4})年)?(' + num + ')月(' + num + ')[日号]');
  const weekday = /(下下|下|这|本|每)?(?:个)?(?:周|星期|礼拜)([一二三四五六日天末1-7])/;
  const monthDay = new RegExp('(?:(下|本|这|每)个?月)?(' + num + ')[号日](?!期|会议室|线|楼|房)');
  const dayOffset = new RegExp('(' + num + ')天后');
  const offsets = {大后天:3,后天:2,明天:1,明日:1,今天:0,今日:0,昨天:-1};
  function readDate(text, today, draft) {
    let m, date;
    // An incomplete date such as 2月29日 means the next real occurrence.
    if ((m = text.match(/\b(?:(\d{4})[-/.])?(\d{1,2})[-/](\d{1,2})(?![\d:点时])/)
      || text.match(/\b(\d{4})\.(\d{1,2})\.(\d{1,2})(?!\d)/) || text.match(calendarDate))) {
      for (let i = 0; i <= 8; i++) {
        const candidate = [m[1] || Number(today.slice(0,4)) + i, D.pad(number(m[2])), D.pad(number(m[3]))].join('-');
        if (D.validDate(candidate) && (m[1] || candidate >= today)) { date = candidate; break; }
        if (m[1]) break;
      }
    } else if ((m = text.match(/(大后天|后天|明天|明日|今天|今日|昨天)(?!的)|[今明](?=早|晚|晨|夜)/))) {
      date = D.shift(today, m[1] ? offsets[m[1]] : Number(m[0] === '明'));
    } else if ((m = text.match(dayOffset))) {
      date = D.shift(today, number(m[1]));
    } else if ((m = text.match(weekday))) {
      const index = '一二三四五六日'.indexOf(m[2]);
      const day = index >= 0 ? index : m[2] === '天' ? 6 : m[2] === '末' ? 5 : Number(m[2]) - 1;
      const weeks = m[1] === '下下' ? 2 : m[1] === '下' ? 1 : 0;
      date = D.shift(D.monday(today), weeks * 7 + day);
      if ((!m[1] || m[1] === '每') && date < today) date = D.shift(date,7);
      if (m[1] === '每') draft.repeat = 'weekly';
    } else if ((m = text.match(monthDay))) {
      const first = m[1] === '下' ? 1 : 0;
      for (let i = first; i <= first + 2; i++) {
        const candidate = D.nextMonth(today, i).slice(0,8) + D.pad(number(m[2]));
        if (D.validDate(candidate) && (m[1] === '本' || m[1] === '这' || candidate >= today)) { date = candidate; break; }
        if (m[1] && m[1] !== '每') break;
      }
      if (m[1] === '每') draft.repeat = 'monthly';
    }
    if (!D.validDate(date)) return text;
    draft.date = date;
    return text.replace(m[0], ' ');
  }
  const recurrence = {daily:/每天|每日|每(?=早|晚|晨|夜)/,workdays:/(?:每个?)?工作日(?!志|报|程)|每?周一[到至~～-]周?五/,weekly:/每个?星期|每周|每个?礼拜/,monthly:/每个?月/};
  const period = '凌晨|清晨|早晨|早上|上午|中午|午后|下午|傍晚|晚上|晚间|夜里|夜间|早|晨|晚|夜';
  const defaultHour = {凌晨:1,清晨:6,早晨:7,早上:8,上午:9,中午:12,午后:14,下午:15,傍晚:18,晚上:19,晚间:19,夜里:22,夜间:22,早:8,晨:7,晚:19,夜:22};
  const timePattern = new RegExp('(?:(' + period + ') *)?(' + num + ') *(?::(\\d{2})(?!\\d)|[点时](?!间)(?: *(?:钟|整(?!理)|(半|一刻|三刻)|(' + num + ') *分?(?!钟)))?)(?: *(am|pm)\\b)?', 'i');
  const spanEnd = new RegExp('^ *[-~～至到—] *' + timePattern.source,'i');
  function readTime(m, inferred = '') {
    const marker = (m[1] || m[6] || inferred).toLowerCase();
    let hour = number(m[2]);
    const minute = m[4] ? {半:30,一刻:15,三刻:45}[m[4]] : number(m[3] || m[5] || '0');
    if (hour < 12 && (/^(午后|下午|傍晚|晚|夜|pm)/.test(marker) || marker === '中午' && hour <= 6)) hour += 12;
    if (hour === 12 && /^(凌晨|am)$/.test(marker)) hour = 0;
    return hour < 24 && minute < 60 ? hour * 60 + minute : null;
  }

  // Read a length as a unit before interpreting the clock. 30分钟后 is a start time.
  const lengthPattern = new RegExp('(?:(?:预计|耗时|时长|持续|时间|用时|大约|约){1,2} *:? *)?(?:半个?小时|一刻钟|(?:(\\d{1,4}(?:\\.\\d{1,2})?|' + digit + '{1,3}) *(?:个?(半)?小时|h(?:ours?)?) *(半)?(?:(' + num + ') *分(?:钟)?)?|(' + num + '|\\d{3,4}) *(?:分钟|min(?:utes?)?|m\\b)))(后|以后|之后)?','i');
  const shortSpan = new RegExp('(^|[^\\d:])(' + num + ') *(?=[到至~～-] *' + num + ' *[点时])');
  function readLength(m) {
    if (m[1]) return Math.round(Number(m[1].includes('.') ? m[1] : number(m[1])) * 60) + (m[2] || m[3] ? 30 : 0) + number(m[4] || '0');
    if (m[5]) return number(m[5]);
    return m[0].includes('一刻钟') ? 15 : 30;
  }
  function timing(text, draft, today, now) {
    const length = text.match(lengthPattern);
    if (length) {
      const n = readLength(length);
      if (length[6] && n > 0 && n <= 1440) {
        const start = now + n;
        draft.date = D.shift(today, Math.floor(start / 1440));
        draft.time = clock(start % 1440);
      } else if (n > 0 && n <= 1440) draft.duration = n;
      else return text;
      text = text.replace(length[0], ' ');
    }
    // 下午三到五点 is short for 下午三点到五点.
    text = text.replace(shortSpan,'$1$2点');
    const t = text.match(timePattern);
    if (t) {
      const start = readTime(t);
      if (start === null) return text;
      draft.time = clock(start);
      const span = text.slice(t.index + t[0].length).match(spanEnd);
      const end = span && readTime(span,t[1]);
      if (end > start) {
        draft.duration = end - start;
        text = text.replace(t[0] + span[0], ' ');
      } else text = text.replace(t[0], ' ');
    } else if (!draft.time) {
      const marker = text.trim().match(new RegExp('^(' + period + ')'));
      if (marker && (marker[1].length > 1 || !/^[早晨晚夜][餐饭睡起安霞]|^晨[读跑练]/.test(text.trim()))) {
        draft.time = clock(defaultHour[marker[1]] * 60);
        text = text.replace(marker[1],' ');
      }
    }
    return text;
  }
  const keywords = {
    健康:/运动|跑步|慢跑|跳绳|健身|锻炼|瑜伽|跳操|游泳|散步|拉伸|骑行|打球|篮球|足球|羽毛球|网球|爬山|冥想|体检|医院|看病|医生|复诊|看牙|吃药|喝水|早睡|睡觉|训练/,
    学习:/学习|读书|看书|阅读|复习|预习|背诵|单词|英语|英文|日语|网课|上课|课程|作业|考试|刷题|备考|练习|论文|笔记|教材|听课|背书/,
    工作:/工作|开会|会议|例会|早会|周会|晨会|讨论|项目|方案|同事|团队|客户|合同|汇报|周报|日报|月报|报告|邮件|投标|需求|开发|上线|代码|产品|设计稿|文档|策划|报销|面试|交付|发票|评审|报价|文件|上班|PPT|PRD|review/i,
    生活:/生活|买|采购|购物|快递|家务|超市|打扫|收拾|洗衣|洗碗|做饭|吃饭|早餐|午餐|晚餐|聚餐|约会|缴费|交费|房租|水电|电影|家人|父母|爸|妈|孩子|朋友|遛狗|宠物|出门|旅行|订票|取件|理发|打电话|浇花|记账/
  };
  function predict(title, categories) {
    const exact = categories.find(c => title.includes(c.name) && !Object.prototype.hasOwnProperty.call(keywords,c.name));
    if (exact) return exact.id;
    for (const [name,regexp] of Object.entries(keywords)) {
      if (regexp.test(title)) {
        const category = categories.find(c => c.name === name);
        if (category) return category.id;
      }
    }
    return '';
  }
  const prompt = /^(?:请|帮我|麻烦|提醒我|记得|记住|记下|安排一下|安排|添加待办|新建待办|我要|我想|需要|然后|接着|再帮我|在(?=\s))[:： ]*/;
  const priority = /[!！★⭐]+|(?:非常|特别|很)?(?:重要|紧急|高优先级|优先处理|优先|加急|星标|务必|必须)(?:的)?/g;
  function extract(text, today, now, categories) {
    const draft = {};
    text = text.trim().replace(/^[-*•·]\s+|^\d+[.、)]\s+/, '');
    const note = text.match(/(?:备注|说明|附注)\s*[:：]\s*(.+)$/);
    if (note) {
      draft.notes = clip(note[1],2000);
      text = text.slice(0,note.index);
    }
    const list = text.match(/(?:子任务|步骤|子项|包括)\s*[:：]?\s*(.+)$/) || text.match(/[：:](?!\d)([^：:]*[、，,][^：:]*)$/);
    if (list) {
      draft.subtasks = list[1].split(/[、，,|]/).map(s => clip(s,150)).filter(Boolean).slice(0,100).map(title => ({title,done:false}));
      text = text.slice(0,list.index);
    }
    for (const c of categories) {
      const tag = '#' + c.name;
      if (text.includes(tag)) {
        draft.cat = c.id;
        text = text.replace(tag, ' ');
        break;
      }
    }
    text = text.replace(priority, () => { draft.important = true; return ' '; });
    if (recurrence.workdays.test(text)) {
      draft.repeat = 'workdays';
      text = text.replace(recurrence.workdays, ' ');
    }
    text = readDate(text, today, draft);
    if (!draft.repeat) for (const [key,regex] of Object.entries(recurrence)) {
      if (regex.test(text)) {
        draft.repeat = key;
        text = text.replace(regex, ' ');
        break;
      }
    }
    text = timing(text.trim().replace(prompt,''), draft, today, now);
    draft.title = clip(text.trim().replace(prompt,'').replace(prompt,'').replace(/^[:：,， ]+|[，, ]+$/g,'').replace(/\s+/g,' '),150);
    return draft;
  }

  function expandWeekdays(part) {
    // The model stores one recurrence per weekday, even when entered as one sentence.
    const days = part.match(/^每(?:周|星期)([一二三四五六日天](?:[、和及](?:周|星期)?[一二三四五六日天]){1,6})/);
    if (!days) return [part];
    const unique = new Set(days[1].replace(/天/g,'日').match(/[一二三四五六日]/g));
    return [...unique].map(day => '每周' + day + part.slice(days[0].length));
  }
  function parse(text, options = {}) {
    if (typeof text !== 'string' || !text.trim()) return [];
    const current = new Date();
    const today = D.validDate(options.today) ? options.today : D.format(current);
    const selected = D.validDate(options.selected) ? options.selected : today;
    const now = minutes(options.now) ?? current.getHours() * 60 + current.getMinutes();
    const categories = [...(options.categories || D.fresh().categories)].sort((a,b) => b.name.length - a.name.length);
    const result = [];
    const normalized = text.replace(/[０-９＃：]/g, c => String.fromCharCode(c.charCodeAt(0)-0xfee0));
    for (const line of normalized.split(/[\n\r;；。]+/)) {
      let date = selected, pending = {}, previous;
      // A comma can introduce a task, a modifier, or a list belonging to a task.
      const parts = line.split(/[,，]|然后|接着/).flatMap(part => expandWeekdays(part.trim()));
      for (let i = 0; i < parts.length; i++) {
        let part = parts[i];
        if (/备注\s*:|说明\s*:|附注\s*:|子任务|步骤|子项|包括|:(?!\d).*、/.test(part)) {
          part = parts.slice(i).join('，');
          i = parts.length - 1;
        }
        const fields = extract(part,today,now,categories);
        const {title,...metadata} = fields;
        if (!title) {
          if (previous && ((!metadata.date && !metadata.time && !metadata.repeat) || i === parts.length-1)) {
            Object.assign(previous, metadata);
          } else Object.assign(pending,metadata);
          continue;
        }
        const task = {title, date, time:'', cat:predict(title,categories),important:false,notes:'',duration:30,subtasks:[],repeat:'none',...pending,...metadata};
        if (task.repeat === 'workdays') {
          const dow = D.asDate(task.date).getDay();
          if (dow === 6 || dow === 0) task.date = D.shift(task.date, dow === 6 ? 2 : 1);
        }
        date = task.date;
        result.push(task);
        previous = task;
        pending = {};
      }
    }
    return result;
  }

  function plan(tasks, {date,start='09:00',end='18:00',breakMinutes=10,now,preserveOrder=false} = {}) {
    const items = [], skipped = [];
    const duration = t => Number.isInteger(t.duration) && t.duration > 0 ? t.duration : 30;
    const day = tasks.filter(t => t.date === date);
    const queue = day.filter(t => !t.done && !t.time);
    if (!preserveOrder) queue.sort((a,b) => Number(!!b.important) - Number(!!a.important));
    const from = minutes(start), until = end === '24:00' ? 1440 : minutes(end);
    const gap = Number.isInteger(breakMinutes) && breakMinutes >= 0 ? breakMinutes : 10;
    if (!D.validDate(date) || from === null || until === null || until <= from) {
      return {items,skipped:queue.map(t => ({id:t.id,reason:'请检查日期和起止时间'}))};
    }
    // Sweep all reserved intervals, including overlapping and out-of-hours events.
    const fixed = day.filter(t => minutes(t.time) !== null).map(t => ({
      start:minutes(t.time) - gap, end:minutes(t.time) + duration(t) + gap
    })).sort((a,b) => a.start - b.start);
    const windows = [];
    let cursor = Math.max(from,Math.ceil((minutes(now) || 0)/5)*5);
    for (const block of fixed) {
      if (cursor >= until) break;
      if (cursor < block.start) windows.push({start:cursor,end:Math.min(block.start,until)});
      cursor = Math.max(cursor,block.end);
    }
    if (cursor < until) windows.push({start:cursor,end:until});
    for (const task of queue) {
      const n = duration(task);
      const slot = windows.find(w => w.end - w.start >= n);
      if (!slot) {
        skipped.push({id:task.id,reason:'没有连续 ' + n + ' 分钟的空档'});
        continue;
      }
      const why = preserveOrder ? '按建议顺序' : task.important ? '重要优先' : '利用空档';
      items.push({id:task.id,date,time:clock(slot.start),reason:why + ' · ' + n + ' 分钟'});
      slot.start += n + gap;
    }
    items.sort((a,b) => a.time.localeCompare(b.time));
    return {items,skipped};
  }
  const api = {parse,plan};
  if (commonJS) module.exports = api;
  else root.ZakSmart = api;
})(globalThis);
