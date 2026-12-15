package com.zakdaily.app;

import android.app.AlertDialog;
import android.view.View;
import android.widget.*;
import org.json.*;
import java.time.*;
import java.time.format.DateTimeFormatter;
import java.util.*;

/** Dialogs for small lists, assistant proposals, and user-selected transfers. */
final class Services extends Ui {
    private final Transfers data;
    private final ChatClient chat=new ChatClient();
    private String provider="",model="",apiKey="";
    Services(MainActivity a){super(a);data=new Transfers(a);}
    void close(){chat.close();data.close();forget();}
    void importFile(JSONObject file){data.importFile(file);}
    private void forget(){provider="";model="";apiKey="";}
    void menu(){
        String[] labels={"日程助手","习惯打卡","清单管理","最近删除",a.automatic.enabled()?"停止自动同步并清除连接信息":"加密同步 · WebDAV","导出加密备份",
                "导入 JSON 备份","导出普通备份","系统通知设置","清除本次 AI 配置","关于 Zak Daily"};
        Runnable[] actions={this::assistant,this::habits,()->new Editor(a).categories(),this::trash,
                ()->{if(a.automatic.enabled()){a.automatic.stop();a.message("已停止自动同步");}else data.sync();},data::encryptedBackup,a::chooseBackup,data::plainBackup,a::notificationSettings,
                ()->{forget();a.message("已清除 AI 服务配置");},
                ()->new AlertDialog.Builder(a).setTitle("Zak Daily  2.0.0")
                        .setMessage("原生 Android · Rust 日程引擎\n\n日程保存在本机。升级前请先在旧版导出普通 JSON 备份，再在此处导入。\n\n通知时间可能受省电策略影响。")
                        .setPositiveButton("关闭",null).show()};
        new AlertDialog.Builder(a).setTitle("更多工具").setItems(labels,(d,w)->actions[w].run()).show();
    }
    private void trash(){
        JSONArray bin=rows(a.state,"trash");
        if(bin.length()==0){a.message("最近删除为空");return;}
        String[] labels=new String[bin.length()];
        for(int i=0;i<labels.length;i++){
            JSONObject t=bin.optJSONObject(i).optJSONObject("task");
            labels[i]=t.optString("title")+"    "+t.optString("date");
        }
        new AlertDialog.Builder(a).setTitle("最近删除 · 点击恢复").setItems(labels,(d,w)->{
            JSONObject t=bin.optJSONObject(w).optJSONObject("task");
            confirm("恢复待办？",labels[w],"恢复",()->a.change("restore","id",t.optString("id")));
        }).show();
    }

    private void habits(){
        LocalDate now=LocalDate.now();String today=now.toString();
        LinearLayout panel=stack();AlertDialog[] current=new AlertDialog[1];
        add(panel,note("今天  "+today+"  ·  点击加减按钮调整记录"),0);
        JSONArray habits=rows(a.state,"habits");
        int visible=0;
        for(int i=0;i<habits.length();i++){
            JSONObject h=habits.optJSONObject(i);
            JSONArray week=rows(h,"days");
            int count=h.optJSONObject("logs").optInt(today);
            boolean due=week.length()==0;
            for(int j=0;j<week.length();j++)if(week.optInt(j)==now.getDayOfWeek().getValue())due=true;
            if((h.optBoolean("archived")||today.compareTo(h.optString("start"))<0||!due)&&count==0)continue;
            visible++;LinearLayout item=card();
            add(item,title(h.optString("name")),0);
            LinearLayout controls=row();int goal=h.optInt("goal",1);
            flex(controls,text(count+" / "+goal+" "+h.optString("unit","次")+(count>=goal?"  ✓":""),14,PINE,true));
            for(int delta:new int[]{-1,1}){
                gap(controls,5);controls.addView(pill(delta<0?"−":"＋",delta>0,()->{
                    int amount=count+delta;if(amount<0||amount>99999)return;
                    JSONObject base=a.state,next=copy(base);
                    JSONObject logs=find(next,"habits",h.optString("id")).optJSONObject("logs");
                    if(amount==0)logs.remove(today);else set(logs,today,amount);
                    current[0].dismiss();a.request("replace",obj("next",next),result->{
                        if(a.checked(result))a.install(base,result.optJSONObject("state"),this::habits);
                    });
                }));
            }
            add(item,controls,8);
            LinearLayout history=row();
            for(int step=6;step>=0;step--){
                LocalDate date=now.minusDays(step);
                int logged=h.optJSONObject("logs").optInt(date.toString());
                TextView day=text(WEEK[date.getDayOfWeek().getValue()-1],12,logged>=goal?PANEL:SUB,false);
                day.setGravity(android.view.Gravity.CENTER);pad(day,0,6);
                day.setBackground(box(logged>=goal?PINE:logged>0?MINT:PAPER,8));
                day.setContentDescription(date+" 已记录 "+logged);flex(history,day);
                if(step!=0)gap(history,4);
            }
            add(item,history,9);add(panel,item,10);
        }
        if(visible==0)add(panel,note("今天还没有安排习惯。"),16);
        add(panel,pill("＋  新建每日习惯",true,()->{current[0].dismiss();newHabit();}),14);
        current[0]=sheet("习惯打卡",panel,null,null);
    }
    private void newHabit(){
        LinearLayout panel=stack();EditText name=field(panel,"名称","","例如阅读",60,false);
        EditText goal=field(panel,"每日目标","1","正整数",5,false);goal.setInputType(android.text.InputType.TYPE_CLASS_NUMBER);
        EditText unit=field(panel,"单位","次","分钟、杯、次",8,false);
        sheet("每日习惯",panel,"创建",()->{
            String label=name.getText().toString().trim(),suffix=unit.getText().toString().trim();
            int n;try{n=Integer.parseInt(goal.getText().toString());}catch(NumberFormatException e){n=0;}
            if(n<=0||label.isEmpty()||suffix.isEmpty()){a.message("请填写习惯名称、目标和单位");return false;}
            JSONObject base=a.state,next=copy(base);
            JSONArray days=new JSONArray();for(int i=1;i<=7;i++)days.put(i);
            rows(next,"habits").put(obj("id",UUID.randomUUID().toString(),"name",label,"start",LocalDate.now().toString(),
                    "goal",n,"unit",suffix,"days",days,"archived",false,"icon",1,"logs",obj()));
            a.request("replace",obj("next",next),result->{
                if(a.checked(result))a.install(base,result.optJSONObject("state"),this::habits);
            });return true;
        });
    }
    void assistant(){
        LinearLayout body=stack();
        add(body,note("所选日期  "+a.selected+"  ·  默认在本机处理"),0);
        EditText input=field(body,"","", "明天上午九点开会 45 分钟\n给周报添加步骤：整理、校对",3000,true);
        LinearLayout quick=row();
        for(String s:new String[]{"智能排程","找45分钟空档","本周工作量"}){
            TextView sample=pill(s,false,()->input.setText(s));pad(sample,3,7);sample.setTextSize(12);
            flex(quick,sample);gap(quick,3);
        }
        add(body,quick,8);
        CheckBox remote=check(body,"本次使用联网 AI",false);
        LinearLayout online=stack();
        add(online,note("仅使用你信任的兼容 Chat Completions 的公网 HTTPS 服务。会发送问题、日期时间和模型名，可能产生费用。密钥仅保存在运行内存中。"),5);
        EditText endpoint=field(online,"HTTPS 地址",provider,"https://…/v1/chat/completions",1024,false);
        EditText engine=field(online,"模型名",model,"模型名称",256,false);
        EditText key=password(online,"API 密钥","仅本次运行",4096);key.setText(apiKey);
        CheckBox include=check(online,"允许发送所选日起 7 天内的待办摘要",false);
        add(online,note("最多 100 条，包含标题、日期、时长、时间、重要性、完成状态和截止日期。"),2);
        online.setVisibility(View.GONE);add(body,online,0);
        remote.setOnCheckedChangeListener((v,enabled)->online.setVisibility(enabled?View.VISIBLE:View.GONE));
        endpoint.addTextChangedListener(new android.text.TextWatcher(){
            public void beforeTextChanged(CharSequence s,int start,int count,int after){}
            public void onTextChanged(CharSequence s,int start,int before,int count){key.setText("");}
            public void afterTextChanged(android.text.Editable s){}
        });
        sheet("日程助手",body,"发送并预览",()->{
            String question=input.getText().toString().trim();
            if(question.isEmpty()){input.setError("请输入问题或安排");return false;}
            boolean use=remote.isChecked();
            if(use){
                String url=endpoint.getText().toString().trim(),m=engine.getText().toString().trim(),secret=key.getText().toString().trim();
                try{CompletionTransport.endpoint(url);}catch(IllegalArgumentException bad){endpoint.setError("请使用公网 HTTPS 的 /chat/completions 地址");return false;}
                if(m.isEmpty()||secret.isEmpty()){a.message("请填写模型名和 API 密钥");return false;}
                provider=url;model=m;apiKey=secret;
            }
            ask(question,use,use&&include.isChecked());return true;
        });
    }
    private void ask(String question,boolean online,boolean include){
        JSONObject base=a.state;
        JSONObject command=obj("text",question,"selected",a.selected.toString(),"include",include,
                "nowTime",LocalTime.now().format(DateTimeFormatter.ofPattern("HH:mm",Locale.ROOT)));
        AlertDialog busy=new AlertDialog.Builder(a).setTitle(online?"正在请求联网 AI…":"正在分析日程…")
                .setNegativeButton("取消",(d,w)->chat.cancel()).show();
        busy.setCanceledOnTouchOutside(false);busy.setOnCancelListener(d->chat.cancel());
        a.request(online?"prompt":"ask",copy(command),result->{
            if(!busy.isShowing())return;
            if(!a.checked(result)){busy.dismiss();return;}
            if(!online){busy.dismiss();review(base,result);return;}
            String send=obj("endpoint",provider,"model",model,"key",apiKey,"id",UUID.randomUUID().toString(),
                    "messages",result.optJSONArray("messages")).toString();
            chat.submit(send,(id,answer,error)->a.ui(()->{
                if(!busy.isShowing())return;
                if(!error.isEmpty()){busy.dismiss();a.message(error);return;}
                a.requestFrom(base,"decode",set(command,"answer",answer),verified->{
                    if(!busy.isShowing())return;busy.dismiss();
                    if(a.checked(verified))review(base,verified);
                });
            }));
        });
    }
    private String summary(JSONObject task){
        StringBuilder s=new StringBuilder(task.optString("title"));
        if(task.optBoolean("done"))s.append("  ✓ 已完成");
        if(task.optBoolean("important"))s.append("  ★");
        s.append("\n").append(task.optBoolean("inbox")?"收件箱":task.optString("date"))
                .append("  ").append(task.optString("time")).append("  ").append(task.optInt("duration",30)).append(" 分钟");
        if(!task.optString("deadline").isEmpty())s.append(" · 截止 ").append(task.optString("deadline"));
        JSONObject group=find(a.state,"categories",task.optString("cat"));if(group!=null)s.append(" · ").append(group.optString("name"));
        JSONArray tags=rows(task,"tags");
        for(int i=0;i<tags.length();i++)s.append("  #").append(tags.optString(i));
        JSONArray steps=rows(task,"subtasks");
        for(int i=0;i<steps.length();i++)s.append("\n  · ").append(steps.optJSONObject(i).optString("title"));
        return s.toString();
    }
    private void review(JSONObject base,JSONObject result){
        LinearLayout body=stack();TextView response=text(result.optString("message"),16,INK,false);response.setTextIsSelectable(true);
        add(body,response,0);
        JSONArray create=rows(result,"create"),updates=rows(result,"updates");
        ArrayList<CheckBox> picks=new ArrayList<>();
        if(create.length()+updates.length()==0){sheet("助手回复",body,null,null);return;}
        add(body,note("仅应用选中的建议。暂时没有改动本机日程。"),16);
        for(int i=0;i<create.length();i++)picks.add(check(body,"新增  "+summary(create.optJSONObject(i)),true));
        for(int i=0;i<updates.length();i++){
            JSONObject patch=updates.optJSONObject(i),old=find(base,"tasks",patch.optString("id"));
            if(old==null){a.message("待办已变化，请重新提问");return;}
            JSONObject next=copy(old);Iterator<String> keys=patch.keys();
            while(keys.hasNext()){String k=keys.next();set(next,k,patch.opt(k));}
            picks.add(check(body,"原安排  "+summary(old)+"\n改为  "+summary(next),true));
        }
        sheet("检查建议",body,"应用所选",()->{
            if(a.state!=base){a.message("本机数据已变化，请重新提问");return true;}
            JSONArray adds=new JSONArray(),edits=new JSONArray();
            for(int i=0;i<picks.size();i++)if(picks.get(i).isChecked()){
                if(i<create.length())adds.put(create.optJSONObject(i));
                else edits.put(updates.optJSONObject(i-create.length()));
            }
            if(adds.length()+edits.length()==0){a.message("请勾选至少一项建议");return false;}
            a.schedule.allTasks();a.change("apply","create",adds,"updates",edits);return true;
        });
    }
}
