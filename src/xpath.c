/* Minimal ABI bridge for the existing static libxml2 build. All pointers
 * returned by libxml2 are freed here, after the Rust callback copies them. */
#define LIBXML_STATIC
#include <libxml/HTMLparser.h>
#include <libxml/xpath.h>
#include <libxml/tree.h>
#include <string.h>
typedef int (*emit_text)(void*,const unsigned char*);
static void lines(xmlNodePtr n) {
    for(;n;n=n->next){
        if(n->type!=XML_ELEMENT_NODE)continue;
        if(!xmlStrcasecmp(n->name,BAD_CAST "br"))xmlNodeSetContent(n,BAD_CAST "\n");
        else if(!xmlStrcasecmp(n->name,BAD_CAST "script")||!xmlStrcasecmp(n->name,BAD_CAST "style"))xmlNodeSetContent(n,NULL);
        else {
            lines(n->children);
            if(!xmlStrcasecmp(n->name,BAD_CAST "p")||!xmlStrcasecmp(n->name,BAD_CAST "div"))xmlAddChild(n,xmlNewText(BAD_CAST "\n"));
        }
    }
}
int reader_xpath(const char* bytes,int len,const unsigned char* expr,int body,emit_text emit,void *arg){
    int ok=0;
    xmlDocPtr doc=htmlReadMemory(bytes,len,NULL,"UTF-8",HTML_PARSE_NONET|HTML_PARSE_RECOVER|HTML_PARSE_NOERROR|HTML_PARSE_NOWARNING);
    if(!doc)return 0;
    if(body)lines(xmlDocGetRootElement(doc));
    xmlXPathContextPtr ctx=xmlXPathNewContext(doc);
    if(ctx){
        xmlXPathObjectPtr obj=xmlXPathEvalExpression(expr,ctx);
        if(obj){
            ok=1;
            if(obj->type==XPATH_NODESET){
                xmlNodeSetPtr set=obj->nodesetval;
                for(int i=0;set && i<set->nodeNr;i++){
                    xmlChar *s=xmlXPathCastNodeToString(set->nodeTab[i]);
                    if(s){ok=emit(arg,s);xmlFree(s);}
                    if(!ok)break;
                }
            }else{
                xmlChar *s=xmlXPathCastToString(obj);
                if(s){ok=emit(arg,s);xmlFree(s);}
            }
            xmlXPathFreeObject(obj);
        }
        xmlXPathFreeContext(ctx);
    }
    xmlFreeDoc(doc);
    return ok;
}
