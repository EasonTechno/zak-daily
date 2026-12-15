package com.zakdaily.app;

import android.app.DatePickerDialog;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.view.*;
import android.widget.*;
import org.json.*;
import java.time.*;
import java.util.*;

import static android.view.ViewGroup.LayoutParams.*;

/** Schedule, month grid, task library and completion reports are platform views. */
final class Schedule extends Ui {
    int page;
    private String query="",category="",filter="全部";
    private int limit=70;
    private final Editor editor;
    private ScrollView scroll;
    private boolean keepPosition;
    private LinearLayout body;
    private JSONArray tasks,categories;
    private final Map<String,int[]> dates=new HashMap<>();
    private final Map<String,JSONObject> groups=new LinkedHashMap<>();
    Schedule(MainActivity a){super(a);editor=new Editor(a);}
    void edit(JSONObject task){keepPosition=task!=null;editor.show(task);}
    private void go(int page){
        this.page=page;keepPosition=false;limit=70;a.render();
    }
    private void day(LocalDate date){
        a.selected=date;reset();go(0);
    }
    void allTasks(){page=2;reset();keepPosition=false;}
    private void reset(){query="";category="";filter="全部";limit=70;}
    boolean back(){
        if(!query.isEmpty()||!category.isEmpty()||!filter.equals("全部")){reset();a.render();return true;}
        if(page!=0||!a.selected.equals(LocalDate.now())){day(LocalDate.now());return true;}
        return false;
    }
    private void index(){
        dates.clear();groups.clear();tasks=rows(a.state,"tasks");categories=rows(a.state,"categories");
        for(int i=0;i<categories.length();i++){
            JSONObject item=categories.optJSONObject(i);if(item!=null)groups.put(item.optString("id"),item);
        }
        for(int i=0;i<tasks.length();i++){
            JSONObject t=tasks.optJSONObject(i);if(t==null||t.optBoolean("inbox"))continue;
            int[] count=dates.computeIfAbsent(t.optString("date"),k->new int[2]);
            count[0]++;if(t.optBoolean("done"))count[1]++;
        }
    }
    private int[] counts(LocalDate date){return dates.getOrDefault(date.toString(),new int[2]);}
    private String label(LocalDate date){
        return date.getMonthValue()+" 月 "+date.getDayOfMonth()+" 日  周"+WEEK[date.getDayOfWeek().getValue()-1];
    }
    private static int color(JSONObject group){return group==null?0xff87aa9d:COLORS[Math.floorMod(group.optInt("color"),COLORS.length)];}
    View render(){
        index();
        int jump=keepPosition&&scroll!=null?scroll.getScrollY():0;keepPosition=false;
        LinearLayout root=stack(),bar=row();pad(bar,12,4);
        View logo=icon("today","回到今天",PINE,()->day(LocalDate.now()));
        bar.addView(logo,dp(38),dp(40));
        TextView brand=text("Zak Daily",20,INK,true);brand.setSingleLine(true);action(brand,()->day(LocalDate.now()));flex(bar,brand);
        tool(bar,"ai","日程助手",a.services::assistant);
        tool(bar,"search","搜索待办",this::search);
        tool(bar,"more","更多工具",a.services::menu);
        root.addView(bar,MATCH_PARENT,WRAP_CONTENT);
        body=stack();body.setPadding(dp(15),dp(5),dp(15),dp(24));
        scroll=new ScrollView(a);scroll.setVerticalScrollBarEnabled(false);scroll.addView(body);
        root.addView(scroll,new LinearLayout.LayoutParams(MATCH_PARENT,0,1));
        if(page==0){hero();week();list();}
        else if(page==1){month();list();}
        else if(page==2)list();
        else reports();
        if(jump>0){ScrollView target=scroll;target.post(()->target.scrollTo(0,jump));}
        LinearLayout tabs=row();tabs.setBackgroundColor(PANEL);pad(tabs,5,6);
        String[] names={"日程","日历","待办库","统计"},icons={"today","month","tasks","stats"};
        for(int i=0;i<4;i++){
            if(i==2){
                View plus=icon("plus","添加待办",PANEL,()->edit(null));
                plus.setBackground(box(PINE,19));plus.setElevation(dp(4));tabs.addView(plus,dp(54),dp(51));
            }
            int n=i;int tint=page==i?PINE:SUB;
            LinearLayout tab=stack();tab.setGravity(Gravity.CENTER);tab.setContentDescription(names[i]);
            tab.addView(icon(icons[i],names[i],tint,null),dp(36),dp(34));
            tab.addView(text(names[i],12,tint,i==page));
            tab.setSelected(page==i);
            action(tab,()->{reset();go(n);});flex(tabs,tab);
        }
        root.addView(tabs,MATCH_PARENT,WRAP_CONTENT);
        return root;
    }

    private void hero(){
        int[] count=counts(a.selected);int total=count[0],done=count[1];
        int percent=total==0?0:Math.round(done*100f/total);
        LinearLayout banner=new LinearLayout(a){
            final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG);
            final Path ridge=new Path();
            @Override protected void dispatchDraw(Canvas c){
                float w=getWidth(),h=getHeight();
                paint.setColor(0xb0fff1b7);
                c.drawCircle(w*.62f,h*.59f,Math.min(dp(17),w*.049f),paint);
                ridge.reset();ridge.moveTo(w*.16f,h);ridge.cubicTo(w*.50f,h*.94f,w*.60f,h*.27f,w,h*.74f);
                ridge.lineTo(w,h);ridge.close();paint.setColor(0x3691d6b3);c.drawPath(ridge,paint);
                ridge.reset();ridge.moveTo(w*.32f,h);ridge.cubicTo(w*.61f,h*.90f,w*.75f,h*.65f,w,h*.75f);
                ridge.lineTo(w,h);ridge.close();paint.setColor(0x403cab85);c.drawPath(ridge,paint);
                super.dispatchDraw(c);
            }
        };
        banner.setClipToOutline(true);banner.setGravity(Gravity.CENTER_VERTICAL);pad(banner,18,19);
        GradientDrawable bg=new GradientDrawable(GradientDrawable.Orientation.TL_BR,
                new int[]{0xffddf6e8,0xffc5eddd});bg.setCornerRadius(dp(23));banner.setBackground(bg);
        LinearLayout words=stack();add(words,text(label(a.selected),14,PINE,true),0);
        String heading=total==0?"安排新日程":done==total?"全部完成":"还有 "+(total-done)+" 项";
        add(words,text(heading,25,INK,true),10);
        add(words,text(total==0?"轻点下方 + 添加待办":"已完成 "+done+" / "+total+" 项",13,PINE,false),6);
        flex(banner,words);
        View ring=new View(a){
            final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
            @Override protected void onDraw(Canvas c){
                float w=getWidth(),r=w/2;
                p.setStyle(Paint.Style.STROKE);p.setStrokeWidth(dp(8));p.setStrokeCap(Paint.Cap.ROUND);
                p.setColor(0xafffffff);c.drawCircle(r,r,r-dp(6),p);
                p.setColor(PINE);c.drawArc(dp(6),dp(6),w-dp(6),w-dp(6),-90,percent*3.6f,false,p);
                p.setTextAlign(Paint.Align.CENTER);p.setTypeface(Typeface.DEFAULT_BOLD);p.setStyle(Paint.Style.FILL);
                p.setTextSize(dp(21));c.drawText(percent+"%",r,r-(p.ascent()+p.descent())/2,p);
            }
        };
        ring.setContentDescription("完成率 "+percent+"%");banner.addView(ring,dp(83),dp(83));
        add(body,banner,0);
    }
    private LinearLayout heading(String name){
        LinearLayout bar=row();flex(bar,title(name));add(body,bar,14);return bar;
    }
    private void dateTools(LinearLayout bar,boolean month){
        TextView now=pill("今天",false,()->{a.selected=LocalDate.now();a.render();});bar.addView(now);
        tool(bar,"prev",month?"上月":"上周",()->shift(month,-1));
        tool(bar,"next",month?"下月":"下周",()->shift(month,1));
    }
    private void shift(boolean month,int offset){
        LocalDate next=month?a.selected.plusMonths(offset):a.selected.plusWeeks(offset);
        if(next.getYear()<1000||next.getYear()>9999)return;
        a.selected=next;a.render();
    }
    private void pick(){
        new DatePickerDialog(a,(d,y,m,n)->day(LocalDate.of(y,m+1,n)),a.selected.getYear(),
                a.selected.getMonthValue()-1,a.selected.getDayOfMonth()).show();
    }
    private LocalDate monday(LocalDate date){return date.minusDays(date.getDayOfWeek().getValue()-1);}
    private void week(){
        LinearLayout bar=heading(a.selected.getYear()+" 年 "+a.selected.getMonthValue()+" 月");
        action(bar.getChildAt(0),this::pick);dateTools(bar,false);
        LinearLayout days=row();LocalDate start=monday(a.selected);
        for(int i=0;i<7;i++){
            LocalDate date=start.plusDays(i);
            boolean selected=date.equals(a.selected);
            LinearLayout cell=stack();cell.setGravity(Gravity.CENTER);pad(cell,0,9);
            if(selected)cell.setBackground(box(PINE,16));
            else if(date.equals(LocalDate.now()))cell.setBackground(box(MINT,16));
            cell.addView(text(WEEK[i],12,selected?PANEL:SUB,false));gap(cell,6);
            cell.addView(text(""+date.getDayOfMonth(),17,selected?PANEL:INK,true));gap(cell,6);
            int[] c=counts(date);View dot=new View(a);dot.setBackground(box(c[0]==0?0:selected?PANEL:c[1]==c[0]?0xff88bdae:AMBER,3));
            cell.addView(dot,dp(5),dp(5));cell.setSelected(selected);
            action(cell,()->{a.selected=date;limit=70;a.render();});flex(days,cell);
        }
        add(body,days,6);
    }
    private void month(){
        LinearLayout bar=heading(a.selected.getYear()+" 年 "+a.selected.getMonthValue()+" 月");
        action(bar.getChildAt(0),this::pick);dateTools(bar,true);
        LinearLayout card=card();pad(card,5,10);
        LinearLayout headings=row();
        for(String wd:WEEK){TextView t=note(wd);t.setGravity(Gravity.CENTER);flex(headings,t);}
        add(card,headings,2);
        LocalDate first=a.selected.withDayOfMonth(1),start=monday(first);
        int count=(first.lengthOfMonth()+first.getDayOfWeek().getValue()+5)/7;
        for(int r=0;r<count;r++){
            LinearLayout week=row();
            for(int i=0;i<7;i++){
                LocalDate date=start.plusDays(r*7+i);boolean selected=date.equals(a.selected),today=date.equals(LocalDate.now());
                int[] num=counts(date);
                LinearLayout cell=stack();cell.setGravity(Gravity.CENTER);pad(cell,0,5);
                if(selected||today)cell.setBackground(box(selected?PINE:MINT,13));
                cell.addView(text(""+date.getDayOfMonth(),15,selected?PANEL:date.getMonth()==first.getMonth()?INK:0xff95aaa4,today||selected));
                gap(cell,3);cell.addView(text(num[0]==0?" ":num[1]+"/"+num[0],10,selected?PANEL:SUB,false));
                cell.setSelected(selected);
                action(cell,()->{a.selected=date;limit=70;a.render();});flex(week,cell);
            }
            add(card,week,4);
        }
        add(body,card,10);
    }

    private void search(){
        LinearLayout content=stack();
        EditText entry=field(content,"",query,"标题、备注、标签或清单名",160,false);
        sheet("搜索全部日程",content,"搜索",()->{reset();query=entry.getText().toString().trim();go(2);return true;});
    }
    private void filters(){
        HorizontalScrollView scroller=new HorizontalScrollView(a);scroller.setHorizontalScrollBarEnabled(false);
        LinearLayout chips=row();
        for(String f:new String[]{"全部","未完成","重要","收件箱","已完成"}){
            chips.addView(pill(f,filter.equals(f)&&category.isEmpty(),()->{filter=f;category="";limit=70;a.render();}));gap(chips,6);
        }
        for(JSONObject cat:groups.values()){
            String id=cat.optString("id");
            chips.addView(pill(cat.optString("name"),id.equals(category),()->{category=id;filter="全部";limit=70;a.render();}));gap(chips,6);
        }
        scroller.addView(chips);add(body,scroller,10);
        if(!query.isEmpty()||!category.isEmpty()){
            JSONObject c=groups.get(category);
            add(body,pill((c==null?"":c.optString("name")+" · ")+query+"   ×",false,()->{reset();a.render();}),9);
        }
    }
    private boolean accept(JSONObject t){
        if(page!=2)return !t.optBoolean("inbox")&&a.selected.toString().equals(t.optString("date"));
        if(!category.isEmpty()&&!category.equals(t.optString("cat")))return false;
        if("重要".equals(filter)&&!t.optBoolean("important"))return false;
        if("收件箱".equals(filter)&&!t.optBoolean("inbox"))return false;
        if("未完成".equals(filter)&&t.optBoolean("done"))return false;
        if("已完成".equals(filter)&&!t.optBoolean("done"))return false;
        JSONObject group=groups.get(t.optString("cat"));
        return query.isEmpty()||(t.optString("title")+" "+t.optString("notes")+" "+t.optString("tags")
                +" "+(group==null?"":group.optString("name"))).toLowerCase(Locale.ROOT).contains(query.toLowerCase(Locale.ROOT));
    }
    private void list(){
        ArrayList<JSONObject> shown=new ArrayList<>();
        for(int i=0;i<tasks.length();i++){
            JSONObject t=tasks.optJSONObject(i);if(t!=null&&accept(t))shown.add(t);
        }
        shown.sort(Comparator.comparing((JSONObject t)->t.optBoolean("done"))
                .thenComparing(t->t.optString("date"))
                .thenComparing(t->t.optString("time").isEmpty()?"99":t.optString("time"))
                .thenComparing(t->!t.optBoolean("important")));
        LinearLayout bar=heading((page==2?"待办库":page==1?label(a.selected):"当日待办")+"  "+shown.size());
        if(page==2){bar.addView(pill("清单管理",false,editor::categories));filters();}
        else bar.addView(pill("智能安排",false,a.services::assistant));
        if(shown.isEmpty()){
            LinearLayout empty=card();empty.setGravity(Gravity.CENTER);pad(empty,18,23);
            empty.addView(icon("today","日程",PINE,null),dp(56),dp(56));
            empty.addView(title(page==2?"暂无匹配的待办":"这天还没有安排"));
            gap(empty,14);
            empty.addView(pill("＋  添加待办",true,()->edit(null)));
            if(tasks.length()==0&&page==0){gap(empty,10);empty.addView(pill("从旧版 JSON 备份导入",false,a::chooseBackup));}
            add(body,empty,11);return;
        }
        for(int i=0;i<Math.min(limit,shown.size());i++)taskRow(shown.get(i));
        if(shown.size()>limit)add(body,pill("继续显示 · 剩余 "+(shown.size()-limit)+" 项",false,
                ()->{keepPosition=true;limit+=70;a.render();}),12);
    }
    private void taskRow(JSONObject t){
        boolean done=t.optBoolean("done");
        LinearLayout outer=card();pad(outer,4,9);
        LinearLayout row=row();
        JSONObject group=groups.get(t.optString("cat"));int tint=color(group);
        row.addView(icon(done?"done":"todo",done?"标记未完成":"完成待办",done?PINE:tint,()->{
            keepPosition=true;a.change("toggle","id",t.optString("id"));
        }),dp(45),dp(48));
        LinearLayout detail=stack();pad(detail,3,3);
        TextView name=text(t.optString("title"),16,done?SUB:INK,!done);
        if(done)name.setPaintFlags(name.getPaintFlags()|Paint.STRIKE_THRU_TEXT_FLAG);
        add(detail,name,0);
        ArrayList<String> meta=new ArrayList<>();
        if(page==2)meta.add(t.optBoolean("inbox")?"收件箱":t.optString("date"));
        if(!t.optString("time").isEmpty())meta.add(t.optString("time"));
        if(t.optInt("duration")>0)meta.add(t.optInt("duration")+" 分钟");
        if(group!=null)meta.add(group.optString("name"));
        if(t.optBoolean("remind"))meta.add("提醒");
        if(!t.optString("repeat","none").equals("none"))meta.add("重复");
        JSONArray steps=rows(t,"subtasks");int completed=0;
        for(int i=0;i<steps.length();i++)if(steps.optJSONObject(i).optBoolean("done"))completed++;
        if(steps.length()>0)meta.add("步骤 "+completed+"/"+steps.length());
        if(!meta.isEmpty())add(detail,note(String.join("  ·  ",meta)),5);
        if(!t.optString("deadline").isEmpty())add(detail,text("截止 "+t.optString("deadline"),12,AMBER,false),4);
        flex(row,detail);
        if(t.optBoolean("important"))row.addView(text("★",18,0xffdf922f,false));
        gap(row,11);outer.addView(row);
        action(outer,()->edit(t));add(body,outer,9);
    }
    private void reports(){
        LinearLayout bar=heading("一周回顾");dateTools(bar,false);
        LocalDate start=monday(a.selected);int total=0,done=0,max=1;
        for(int i=0;i<7;i++){int[] n=counts(start.plusDays(i));total+=n[0];done+=n[1];max=Math.max(max,n[0]);}
        LinearLayout panel=card();add(panel,note(start+"  —  "+start.plusDays(6)),0);
        add(panel,text("完成 "+done+" / "+total+" 项",24,INK,true),10);
        add(panel,note("深绿为已完成，浅绿为未完成"),6);
        LinearLayout chart=row();
        for(int i=0;i<7;i++){
            LocalDate day=start.plusDays(i);int[] n=counts(day);
            LinearLayout col=stack();col.setGravity(Gravity.CENTER);col.addView(note(n[1]+"/"+n[0]));gap(col,6);
            LinearLayout holder=stack();holder.setGravity(Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL);
            int all=n[0]*108/max,marked=n[1]*108/max;
            View rest=new View(a);rest.setBackground(box(MINT,4));holder.addView(rest,dp(19),dp(all-marked));
            View finished=new View(a);finished.setBackground(box(PINE,4));holder.addView(finished,dp(19),dp(marked));
            col.addView(holder,dp(23),dp(108));gap(col,6);col.addView(note(WEEK[i]));
            action(col,()->day(day));flex(chart,col);
        }
        add(panel,chart,17);add(body,panel,12);
        add(body,title("清单进度"),20);
        Map<String,int[]> byCategory=new LinkedHashMap<>();
        for(int i=0;i<tasks.length();i++){
            JSONObject t=tasks.optJSONObject(i);
            String date=t.optString("date");
            if(t.optBoolean("inbox")||date.compareTo(start.toString())<0||date.compareTo(start.plusDays(6).toString())>0)continue;
            int[] n=byCategory.computeIfAbsent(t.optString("cat"),k->new int[2]);n[0]++;if(t.optBoolean("done"))n[1]++;
        }
        if(byCategory.isEmpty())add(body,note("本周还没有安排。"),12);
        for(Map.Entry<String,int[]> entry:byCategory.entrySet()){
            JSONObject c=groups.get(entry.getKey());int[] n=entry.getValue();
            LinearLayout item=card(),head=row();flex(head,title(c==null?"未分类":c.optString("name")));
            head.addView(note(n[1]+" / "+n[0]));add(item,head,0);
            ProgressBar meter=new ProgressBar(a,null,android.R.attr.progressBarStyleHorizontal);
            meter.setProgressTintList(android.content.res.ColorStateList.valueOf(color(c)));meter.setMax(n[0]);meter.setProgress(n[1]);
            add(item,meter,7);add(body,item,9);
        }
    }
}
