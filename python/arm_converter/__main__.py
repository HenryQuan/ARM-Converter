import sys
from arm_converter import convert_arm32, convert_arm64

def main():
    print("Enter instructions: (end with Ctrl+Z)")
    input_text = sys.stdin.read()
    print("ARM32:")
    print(convert_arm32(input_text))

    print("\nARM64:")
    print(convert_arm64(input_text))

if __name__ == "__main__":
    main()
