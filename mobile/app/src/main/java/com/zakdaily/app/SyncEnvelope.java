package com.zakdaily.app;

import java.util.Base64;
import java.util.HashMap;
import java.util.Map;

/**
 * Accept only the six scalar fields in a native sync envelope. Canonicalize
 * their order so a subsequent GET can verify the exact ciphertext uploaded.
 * Rust authenticates and decrypts it separately.
 */
final class SyncEnvelope {
    private static String decode(String field,int size){
        if(field==null||field.length()<2||!field.startsWith("\"")||!field.endsWith("\""))
            throw new IllegalArgumentException();
        String value=field.substring(1,field.length()-1).replace("\\/","/");
        byte[] bytes=Base64.getDecoder().decode(value);
        if((size<0?bytes.length<16:bytes.length!=size)||!Base64.getEncoder().encodeToString(bytes).equals(value))
            throw new IllegalArgumentException();
        return value;
    }
    static String checked(String body){
        if(body==null||body.length()>CompletionTransport.MAX_SYNC||!body.startsWith("{")||!body.endsWith("}"))
            throw new IllegalArgumentException();
        Map<String,String> fields=new HashMap<>();
        for(String pair:body.substring(1,body.length()-1).split(",",7)){
            int split=pair.indexOf(':');
            if(split<2||split>32||fields.put(pair.substring(0,split).trim(),pair.substring(split+1).trim())!=null)
                throw new IllegalArgumentException();
        }
        if(fields.size()!=6||!"\"zak-daily-sync\"".equals(fields.get("\"format\""))||
                !"1".equals(fields.get("\"version\""))||!"600000".equals(fields.get("\"iterations\"")))
            throw new IllegalArgumentException();
        String salt=decode(fields.get("\"salt\""),16),iv=decode(fields.get("\"iv\""),12);
        String encrypted=decode(fields.get("\"ciphertext\""),-1);
        return "{\"format\":\"zak-daily-sync\",\"version\":1,\"iterations\":600000,"
                +"\"salt\":\""+salt+"\",\"iv\":\""+iv+"\",\"ciphertext\":\""+encrypted+"\"}";
    }
}
