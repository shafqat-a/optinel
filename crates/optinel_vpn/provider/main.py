def run(request):
    action=request["action"]
    if action=="import":
        return inspect_file(request["path"])
    try:
        client=NM.Client.new(None)
    except GLib.Error:
        client = None
    if client and not client.get_nm_running():
        client = None
    if action=="status":
        return status(client,request["profiles"])
    require(client, "Cannot reach NetworkManager. Check the system network service.")
    p=request["profile"]
    if action=="start":
        start(client,p,request.get("secrets",{}))
    elif action=="stop":
        stop(client,p,expected=request.get("activation"))
    else:
        raise ProfileError("Unknown VPN action.")
    return {}


if __name__=="__main__":
    import sys
    try:
        reply={"result":run(json.load(sys.stdin))}
    except ProfileError as error:
        reply={"error":str(error)}
    except (OSError,PermissionError):
        reply={"error":"Check access to the configuration, certificate and NetworkManager service."}
    except (ValueError,KeyError,TypeError,IndexError,configparser.Error):
        reply={"error":"Invalid VPN configuration. Check the addresses, keys and provider settings."}
    except GLib.Error:
        reply={"error":"NetworkManager rejected these VPN settings or is unavailable."}
    except Exception:
        reply={"error":"The VPN provider could not complete this action. Check the installed provider and profile."}
    print(json.dumps(reply))
