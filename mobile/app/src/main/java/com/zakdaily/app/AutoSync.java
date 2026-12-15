package com.zakdaily.app;

import android.os.Handler;
import android.os.Looper;
import org.json.*;

import static com.zakdaily.app.Ui.*;

/** Optional, memory-only account. A stale snapshot can never replace newer local data. */
final class AutoSync {
    private final MainActivity a;
    private final Handler handler=new Handler(Looper.getMainLooper());
    private final WebDavClient dav=new WebDavClient();
    private boolean foreground;
    private int generation;
    private String url,user,pw,key,version;
    private JSONObject synced;
    AutoSync(MainActivity a){this.a=a;}
    boolean enabled(){return url!=null;}
    void start(String file,String account,String password,String phrase,String tag){
        stop();url=file;user=account;pw=password;key=phrase;version=tag;synced=a.state;
        schedule(60000);
    }
    void stop(){
        generation++;dav.cancel();handler.removeCallbacksAndMessages(null);
        url=user=pw=key=version=null;synced=null;
    }
    void close(){stop();dav.close();}
    void foreground(boolean visible){
        foreground=visible;
        if(!visible){generation++;dav.cancel();handler.removeCallbacksAndMessages(null);}
        else schedule(5000);
    }
    private void schedule(int ms){
        handler.removeCallbacksAndMessages(null);
        if(foreground&&enabled())handler.postDelayed(this::poll,ms);
    }
    private void fail(String error){stop();a.message("自动同步已暂停。"+error);}
    private void poll(){
        if(!enabled()||!foreground)return;
        if(!a.available()){schedule(12000);return;}
        new Check().read();
    }
    private final class Check {
        final JSONObject base=a.state;
        final int ticket=++generation;
        boolean current(){
            if(ticket!=generation||!enabled()||!foreground)return false;
            if(base!=a.state||!a.available()){schedule(12000);return false;}
            return true;
        }
        boolean accept(JSONObject reply){
            if(!current())return false;
            if(reply.optBoolean("ok"))return true;
            fail("请手动预览。");return false;
        }
        void read(){
            dav.submit(url,user,pw,"",null,(status,tag,body,error)->a.ui(()->{
                if(!current())return;
                if(!error.isEmpty()){fail(error);return;}
                if(tag.equals(version)&&base==synced){schedule(60000);return;}
                try{
                    JSONObject remote=new JSONObject(body);
                    a.requestFrom(base,"open",obj("pass",key,"envelope",remote),opened->{
                        if(!accept(opened))return;
                        a.requestFrom(base,"merge",obj("remote",opened.optJSONObject("state")),result->{
                            if(!accept(result))return;
                            JSONObject merged=result.optJSONObject("state");
                            for(String kind:new String[]{"tasks","categories","templates","habits"}){
                                JSONArray items=rows(merged,kind);
                                for(int i=0;i<items.length();i++){
                                    String id=items.optJSONObject(i).optString("id");
                                    if(id.startsWith("conflict-")&&find(base,kind,id)==null){
                                        fail("存在冲突，请手动预览。");return;
                                    }
                                }
                            }
                            if(merged.toString().equals(opened.optJSONObject("state").toString()))commit(merged,tag);
                            else write(merged,tag);
                        });
                    });
                }catch(JSONException e){fail("无法读取加密文件。");}
            }));
        }
        void write(JSONObject merged,String tag){
            a.requestFrom(merged,"seal",obj("pass",key),sealed->{
                if(!accept(sealed))return;
                String body=SyncEnvelope.checked(sealed.optJSONObject("envelope").toString().replace("\\/","/"));
                dav.submit(url,user,pw,tag,body,(status,v,unused,error)->a.ui(()->{
                    if(!current())return;
                    if(!error.isEmpty()){fail(error);return;}
                    dav.submit(url,user,pw,"",null,(code,newTag,read,issue)->a.ui(()->{
                        if(!current())return;
                        if(!issue.isEmpty()||!body.equals(read)){fail("云端文件已变化，请手动核对。");return;}
                        commit(merged,newTag);
                    }));
                }));
            });
        }
        void commit(JSONObject next,String tag){
            if(!current())return;
            if(next.toString().equals(base.toString())){synced=base;version=tag;}
            else a.install(base,next,()->{if(ticket==generation){synced=a.state;version=tag;}});
            schedule(60000);
        }
    }
}
