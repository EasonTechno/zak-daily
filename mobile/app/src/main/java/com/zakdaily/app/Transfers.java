package com.zakdaily.app;

import android.app.AlertDialog;
import android.widget.*;
import org.json.*;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.function.Consumer;

/** Local files and user-initiated server synchronization. No connection settings on disk. */
final class Transfers extends Ui {
    private final WebDavClient dav=new WebDavClient();
    Transfers(MainActivity a){super(a);}
    void close(){dav.close();}
    private AlertDialog waitFor(String title){
        LinearLayout panel=row();pad(panel,20,20);panel.addView(new ProgressBar(a),dp(30),dp(30));
        gap(panel,12);flex(panel,note(title));
        AlertDialog busy=new AlertDialog.Builder(a).setView(panel).setNegativeButton("取消",(d,w)->dav.cancel()).show();
        busy.setOnCancelListener(d->dav.cancel());busy.setCanceledOnTouchOutside(false);return busy;
    }
    private String totals(JSONObject state){
        return rows(state,"tasks").length()+" 项待办 · "+rows(state,"habits").length()+" 个习惯 · "
                +rows(state,"categories").length()+" 个清单 · "+rows(state,"trash").length()+" 项已删除";
    }
    private String envelope(JSONObject obj){
        return SyncEnvelope.checked(obj.toString().replace("\\/","/"));
    }
    void plainBackup(){
        confirm("导出普通备份？","导出的 JSON 文件包含明文待办、备注、清单和习惯。请妥善保管。","导出",
                ()->a.saveBackup("zak-daily-"+LocalDate.now()+".json",a.state.toString()));
    }
    void encryptedBackup(){
        LinearLayout panel=stack();add(panel,note("请单独保管口令，遗失后无法恢复此备份。"),1);
        EditText pass=password(panel,"加密口令","至少 14 个字符",512),again=password(panel,"确认口令","再次输入口令",512);
        sheet("导出加密备份",panel,"加密",()->{
            if(!pass.getText().toString().equals(again.getText().toString())){again.setError("两次口令不同");return false;}
            AlertDialog busy=waitFor("正在本机加密…");
            a.request("seal",obj("pass",pass.getText().toString()),result->{
                if(!busy.isShowing())return;busy.dismiss();
                if(a.checked(result))a.saveBackup("zak-daily-encrypted-"+LocalDate.now()+".json",envelope(result.optJSONObject("envelope")));
            });
            return true;
        });
    }
    void importFile(JSONObject input){
        a.automatic.stop();
        JSONObject base=a.state;
        if(input.has("format")){
            LinearLayout panel=stack();EditText pass=password(panel,"备份口令","输入导出时的口令",512);
            sheet("打开加密备份",panel,"预览",()->{
                AlertDialog busy=waitFor("正在验证备份…");
                a.request("open",obj("pass",pass.getText().toString(),"envelope",input),reply->{
                    if(!busy.isShowing())return;
                    if(!a.checked(reply)){busy.dismiss();return;}
                    JSONObject source=reply.optJSONObject("state");
                    merge(base,source,busy,next->{
                        busy.dismiss();
                        preview(base,source,next,"合并到本机",()->a.install(base,next,()->a.message("已导入加密备份")));
                    });
                });return true;
            });
        }else{
            a.request("import",obj("next",input),reply->{
                if(!a.checked(reply))return;
                JSONObject next=reply.optJSONObject("state");
                confirm("用备份替换本机数据？","当前\n"+totals(base)+"\n\n备份\n"+totals(next)
                        +"\n\n现有日程会被替换。建议先导出本机备份。","确认替换",
                        ()->a.install(base,next,()->a.message("已导入日程")));
            });
        }
    }
    private void merge(JSONObject base,JSONObject source,AlertDialog busy,Consumer<JSONObject> done){
        a.requestFrom(base,"merge",obj("remote",source),reply->{
            if(!busy.isShowing())return;
            if(!a.checked(reply)){busy.dismiss();return;}
            done.accept(reply.optJSONObject("state"));
        });
    }
    private void preview(JSONObject base,JSONObject source,JSONObject merged,String label,Runnable apply){
        LinearLayout panel=stack();add(panel,title("本机"),2);add(panel,note(totals(base)),6);
        add(panel,title(source==null?"将创建新文件":"待合并文件"),16);
        if(source!=null)add(panel,note(totals(source)),6);
        add(panel,title("合并后"),16);add(panel,note(totals(merged)),6);
        ArrayList<String> examples=new ArrayList<>();int count=0;
        for(String key:new String[]{"tasks","categories","habits","templates"}){
            JSONArray items=rows(merged,key);
            for(int i=0;i<items.length();i++){
                JSONObject item=items.optJSONObject(i);
                if(item!=null&&item.optString("id").startsWith("conflict-")){
                    if(examples.size()<5)examples.add(item.optString("title",item.optString("name")));
                    count++;
                }
            }
        }
        if(count>0)add(panel,text("保留 "+count+" 份冲突副本\n"+String.join("\n",examples),14,AMBER,true),14);
        add(panel,note("合并会同步修改和删除记录。两端独立编辑的版本会保留为冲突副本。"),14);
        sheet("合并预览",panel,label,()->{
            if(base!=a.state){a.message("本机数据已变化，请重新预览。");return true;}
            apply.run();return true;
        });
    }
    void sync(){
        LinearLayout panel=stack();
        add(panel,note("使用自己信任的 WebDAV。仅支持公网 HTTPS、443 端口和强 ETag，文件上限 6 MiB。先创建上级文件夹。"),2);
        EditText file=field(panel,"文件地址","","https://dav.example.org/zak.json",1024,false);
        file.setInputType(android.text.InputType.TYPE_CLASS_TEXT|android.text.InputType.TYPE_TEXT_VARIATION_URI);
        EditText name=field(panel,"账号（可选）","","用户名",512,false);
        EditText secret=password(panel,"应用密码","与账号同时填写或同时留空",4096);
        EditText pass=password(panel,"独立加密口令","至少 14 个字符",512);
        EditText again=password(panel,"确认加密口令","再次输入",512);
        add(panel,note("加密口令不会发送给服务商，遗失后无法恢复。"),14);
        CheckBox auto=check(panel,"本次运行中，每分钟在前台自动同步",false);
        add(panel,note("开启后将保留连接信息和口令至本次运行结束。遇到冲突会暂停。"),8);
        sheet("加密同步",panel,"读取并预览",()->{
            String url=file.getText().toString().trim(),user=name.getText().toString().trim();
            String pw=secret.getText().toString(),key=pass.getText().toString();
            if(key.trim().length()<14||key.equals(pw)){pass.setError("请使用独立长口令");return false;}
            if(!key.equals(again.getText().toString())){again.setError("两次口令不同");return false;}
            try{
                CompletionTransport.syncEndpoint(url);
                CompletionTransport.syncHeaders("GET",user,pw,"");
            }catch(IllegalArgumentException e){a.message("请核对公网 HTTPS 文件地址、用户名和应用密码。");return false;}
            a.automatic.stop();new Session(url,user,pw,key,auto.isChecked()).read();return true;
        });
    }

    /** Do not save merged state until the server has accepted and returned the exact encrypted file. */
    private final class Session {
        final JSONObject base=a.state;
        final String url,user,pw,key;
        final boolean auto;
        Session(String url,String user,String pw,String key,boolean auto){
            this.url=url;this.user=user;this.pw=pw;this.key=key;this.auto=auto;
        }
        void read(){
            AlertDialog busy=waitFor("正在读取加密文件…");
            dav.submit(url,user,pw,"",null,(status,tag,body,error)->a.ui(()->{
                if(!busy.isShowing())return;
                if(status==404){
                    busy.dismiss();preview(base,null,base,"创建并同步",()->write(base,""));return;
                }
                if(!error.isEmpty()){busy.dismiss();a.message(error);return;}
                try{
                    JSONObject file=new JSONObject(body);
                    a.requestFrom(base,"open",obj("pass",key,"envelope",file),reply->{
                        if(!busy.isShowing())return;
                        if(!a.checked(reply)){busy.dismiss();return;}
                        JSONObject source=reply.optJSONObject("state");
                        merge(base,source,busy,next->{
                            busy.dismiss();preview(base,source,next,"确认同步",()->write(next,tag));
                        });
                    });
                }catch(JSONException malformed){busy.dismiss();a.message("无法读取云端加密文件");}
            }));
        }
        void write(JSONObject next,String tag){
            AlertDialog busy=waitFor("正在加密并核对云端内容…");
            a.requestFrom(next,"seal",obj("pass",key),reply->{
                if(!busy.isShowing())return;
                if(!a.checked(reply)){busy.dismiss();return;}
                if(base!=a.state){busy.dismiss();a.message("本机数据已变化，请重新预览。");return;}
                String body=envelope(reply.optJSONObject("envelope"));
                busy.getButton(AlertDialog.BUTTON_NEGATIVE).setEnabled(false);busy.setCancelable(false);
                dav.submit(url,user,pw,tag,body,(status,etag,ignored,error)->a.ui(()->{
                    if(!busy.isShowing())return;
                    if(!error.isEmpty()){busy.dismiss();a.message(error);return;}
                    dav.submit(url,user,pw,"",null,(code,v,copy,issue)->a.ui(()->{
                        if(!busy.isShowing())return;
                        busy.dismiss();
                        if(!issue.isEmpty()||!body.equals(copy)){a.message("云端核对失败，本机未替换。请重新预览。");return;}
                        a.install(base,next,()->{
                            if(auto)a.automatic.start(url,user,pw,key,v);
                            a.message(auto?"已同步并开启前台自动同步":"已同步并验证云端文件");
                        });
                    }));
                }));
            });
        }
    }
}
