# python3 -I run.py aN.py : runs a script of this folder with the folder on the path
import sys,os,runpy
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); runpy.run_path(os.path.join(sys.path[0],sys.argv[1]))
